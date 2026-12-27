use leptos::prelude::*;
use pulsenode_shared::WsBroadcastEvent;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{MessageEvent, WebSocket};

#[component]
pub fn LiveTelemetryStream(ws_url: String) -> impl IntoView {
    let (status, set_status) = signal("Connecting WS...".to_string());
    let (events, set_events) = signal::<Vec<String>>(Vec::new());

    Effect::new(move |_| {
        if let Ok(ws) = WebSocket::new(&ws_url) {
            let set_status_open = set_status;
            let on_open = Closure::<dyn FnMut()>::new(move || {
                set_status_open.set("WS Connected".to_string());
            });
            ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));
            on_open.forget();

            let set_status_err = set_status;
            let on_err = Closure::<dyn FnMut()>::new(move || {
                set_status_err.set("WS Standby (HTTP polling)".to_string());
            });
            ws.set_onerror(Some(on_err.as_ref().unchecked_ref()));
            on_err.forget();

            let set_events_msg = set_events;
            let on_msg = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
                if let Some(txt) = e.data().as_string() {
                    let formatted = match serde_json::from_str::<WsBroadcastEvent>(&txt) {
                        Ok(WsBroadcastEvent::Telemetry {
                            server_name,
                            cpu_percent,
                            memory_percent,
                            containers_count,
                            ..
                        }) => format!(
                            "[TELEMETRY] {server_name}: CPU {cpu_percent:.1}% | RAM {memory_percent:.1}% | Containers {containers_count}"
                        ),
                        Ok(WsBroadcastEvent::Alert {
                            server_name,
                            severity,
                            message,
                            ..
                        }) => format!("[ALERT:{severity}] {server_name}: {message}"),
                        Ok(WsBroadcastEvent::ContainerEvent {
                            server_id,
                            container_id,
                            action,
                            status,
                        }) => format!("[CONTAINER] server #{server_id} {action} {container_id} -> {status}"),
                        Err(_) => txt,
                    };

                    set_events_msg.update(|list| {
                        list.insert(0, formatted);
                        list.truncate(6);
                    });
                }
            });
            ws.set_onmessage(Some(on_msg.as_ref().unchecked_ref()));
            on_msg.forget();
        }
    });

    view! {
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
            <div class="flex items-center justify-between">
                <span class="text-xs font-semibold uppercase tracking-wider text-slate-400">
                    "Leptos WASM Live Stream"
                </span>
                <span class="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-[11px] font-medium text-emerald-300">
                    {move || status.get()}
                </span>
            </div>
            <ul class="mt-2 space-y-1 font-mono text-[11px] text-slate-300">
                <For
                    each=move || events.get()
                    key=|item| item.clone()
                    children=move |item| view! { <li class="truncate">{item}</li> }
                />
            </ul>
        </div>
    }
}

#[wasm_bindgen]
pub fn mount_pulsenode_feed(element_id: &str, ws_url: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(el) = doc.get_element_by_id(element_id) else {
        return;
    };
    let Ok(html_el) = el.dyn_into::<web_sys::HtmlElement>() else {
        return;
    };

    let url = ws_url.to_string();
    let handle = mount_to(html_el, move || view! { <LiveTelemetryStream ws_url=url.clone() /> });
    handle.forget();
}
