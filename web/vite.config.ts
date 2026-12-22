import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

function resolveBasePath(): string {
  const raw = process.env.VITE_BASE_PATH?.trim();
  if (!raw) return './';
  return raw.endsWith('/') ? raw : `${raw}/`;
}

export default defineConfig({
  base: resolveBasePath(),
  plugins: [react()],
  server: {
    port: 5174,
    fs: {
      allow: ['..'],
    },
  },
});
