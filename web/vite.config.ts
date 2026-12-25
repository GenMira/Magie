import * as fs from 'node:fs';
import * as path from 'node:path';
import { defineConfig, type Plugin } from 'vite';
import react from '@vitejs/plugin-react';

function resolveBasePath(): string {
  const raw = process.env.VITE_BASE_PATH?.trim();
  if (!raw) return './';
  return raw.endsWith('/') ? raw : `${raw}/`;
}

function serveRootExamplesPlugin(): Plugin {
  const examplesRoot = path.resolve(__dirname, '../examples');
  const prefix = '/examples/';

  return {
    name: 'serve-root-examples',
    configureServer(server) {
      const base = server.config.base;
      const realRoot = fs.realpathSync(examplesRoot);

      server.middlewares.use(async (req, res, next) => {
        if ((req.method !== 'GET' && req.method !== 'HEAD') || !req.url) return next();
        const requestPath = req.url.split('?', 1)[0];
        const pathname = requestPath.startsWith(base) ? `/${requestPath.slice(base.length)}` : requestPath;
        if (!pathname.startsWith(prefix)) return next();

        let relativePath: string;
        try {
          relativePath = decodeURIComponent(pathname.slice(prefix.length));
        } catch {
          res.writeHead(400).end();
          return;
        }
        const filePath = path.resolve(examplesRoot, relativePath);
        if (!filePath.startsWith(examplesRoot + path.sep) || relativePath.includes('\0')) {
          res.writeHead(403).end();
          return;
        }
        const extension = path.extname(filePath);
        if (extension !== '.json' && extension !== '.magie') {
          res.writeHead(404).end();
          return;
        }

        try {
          const realFile = await fs.promises.realpath(filePath);
          if (!realFile.startsWith(realRoot + path.sep)) {
            res.writeHead(403).end();
            return;
          }
          const stat = await fs.promises.stat(realFile);
          if (!stat.isFile()) {
            res.writeHead(404).end();
            return;
          }
          const content = req.method === 'GET' ? await fs.promises.readFile(realFile) : undefined;
          res.writeHead(200, {
            'Content-Type': extension === '.json' ? 'application/json; charset=utf-8' : 'text/plain; charset=utf-8',
            'Content-Length': content?.length ?? stat.size,
            'Cache-Control': 'no-store',
          });
          res.end(content);
        } catch (error) {
          const { code } = error as NodeJS.ErrnoException;
          if (code === 'ENOENT' || code === 'ENOTDIR') {
            res.writeHead(404).end();
          } else {
            next(error);
          }
        }
      });
    },
    writeBundle({ dir }) {
      if (dir) fs.cpSync(examplesRoot, path.join(dir, 'examples'), { recursive: true });
    },
  };
}

export default defineConfig({
  base: resolveBasePath(),
  plugins: [react(), serveRootExamplesPlugin()],
  server: {
    port: 5174,
    fs: {
      allow: ['..'],
    },
  },
});
