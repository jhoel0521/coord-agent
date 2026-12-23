// @ts-check
import react from '@astrojs/react';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'astro/config';

export default defineConfig({
  output: 'static',
  integrations: [react()],
  vite: {
    plugins: [tailwindcss()],
    // Solo en desarrollo; en producción lo reenvía Caddy.
    server: { proxy: { '/api': 'http://localhost:8000' } },
  },
});
