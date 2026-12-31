// @ts-check
import react from '@astrojs/react';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'astro/config';

// Las mismas direcciones que entrega Caddyfile. Lo demás da 404.
const PLACES = /^\/(chats|tablero|pcs|buscar|ajustes|entrar|activar|chats\/\d+|pcs\/\d+)\/?$/;

/** @type {import('astro').AstroIntegration} */
const places = {
  name: 'coord-direcciones',
  hooks: {
    'astro:server:setup': ({ server }) => {
      server.middlewares.use((req, _res, next) => {
        const [path = '', query] = (req.url ?? '').split('?');
        if (PLACES.test(path)) req.url = query ? `/?${query}` : '/';
        next();
      });
    },
  },
};

export default defineConfig({
  output: 'static',
  integrations: [react(), places],
  devToolbar: { enabled: false },
  vite: {
    plugins: [tailwindcss()],
    // Solo en desarrollo; en producción lo reenvía Caddy.
    server: { proxy: { '/api': process.env.COORD_API ?? 'http://localhost:8000' } },
  },
});
