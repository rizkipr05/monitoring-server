import { api, setAuth } from '../core/api.js';

export const AuthService = {
    async login(email, password) {
        const res = await api('/api/v1/auth/login', {
            method: 'POST',
            body: { email, password },
        });
        setAuth(res.token, res.user);
        return res;
    },

    async register(name, email, password) {
        const res = await api('/api/v1/auth/register', {
            method: 'POST',
            body: { name, email, password },
        });
        setAuth(res.token, res.user);
        return res;
    },

    me() {
        return api('/api/v1/auth/me');
    },
};
