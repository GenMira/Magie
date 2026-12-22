'use strict';

const { spawn } = require('node:child_process');

class MagieLspClient {
  #child;
  #closed;
  #failure;
  #stopping;
  #nextId = 1;
  #pending = new Map();
  #buffer = Buffer.alloc(0);
  #bodyLength;
  #onNotification;
  #requestTimeout;

  constructor(binaryPath, {
    cwd,
    requestTimeout = 10_000,
    onNotification,
    onStderr,
    onExit,
  } = {}) {
    this.#requestTimeout = requestTimeout;
    this.#onNotification = onNotification;
    this.#child = spawn(binaryPath, ['lsp'], {
      cwd,
      stdio: ['pipe', 'pipe', 'pipe'],
      windowsHide: true,
    });

    const child = this.#child;
    child.stdin.on('error', (error) => this.#fail(error));
    child.on('error', (error) => this.#fail(error));
    child.stdout.on('data', (chunk) => {
      try {
        this.#read(chunk);
      } catch (error) {
        this.#fail(error);
        child.kill();
      }
    });
    child.stderr.setEncoding('utf8');
    child.stderr.on('data', (chunk) => onStderr?.(chunk));
    this.#closed = new Promise((resolve) => {
      child.once('close', (code, signal) => {
        const status = { code, signal, error: this.#failure };
        const reason = signal || 'code ' + code;
        this.#fail(new Error('magie lsp exited (' + reason + ')'));
        resolve(status);
        onExit?.(status);
      });
    });
  }

  request(method, params) {
    if (this.#stopping) return Promise.reject(new Error('magie lsp is stopping'));
    return this.#request(method, params, this.#requestTimeout);
  }

  notify(method, params) {
    if (this.#stopping) throw new Error('magie lsp is stopping');
    this.#write({ method, params });
  }

  stop() {
    this.#stopping ??= this.#shutdown();
    return this.#stopping;
  }

  #request(method, params, timeoutMs) {
    const id = this.#nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.#pending.delete(id);
        reject(new Error('magie lsp request timed out: ' + method));
      }, timeoutMs);

      this.#pending.set(id, { resolve, reject, timer });
      try {
        this.#write({ id, method, params });
      } catch (error) {
        clearTimeout(timer);
        this.#pending.delete(id);
        reject(error);
      }
    });
  }

  #write(message) {
    if (this.#failure) throw this.#failure;
    const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...message }), 'utf8');
    const header = Buffer.from('Content-Length: ' + body.length + '\r\n\r\n', 'ascii');
    this.#child.stdin.write(Buffer.concat([header, body]));
  }

  #read(chunk) {
    if (this.#failure) return;
    this.#buffer = this.#buffer.length ? Buffer.concat([this.#buffer, chunk]) : chunk;
    for (;;) {
      if (this.#bodyLength === undefined) {
        const separator = this.#buffer.indexOf('\r\n\r\n');
        if (separator < 0) {
          if (this.#buffer.length > 8192) throw new Error('Invalid magie lsp frame header');
          return;
        }
        const header = this.#buffer.toString('ascii', 0, separator);
        const match = /^Content-Length:[ \t]*(\d+)[ \t]*$/im.exec(header);
        const length = Number(match?.[1]);
        if (!Number.isSafeInteger(length) || length <= 0) {
          throw new Error('Invalid magie lsp Content-Length');
        }
        this.#bodyLength = length;
        this.#buffer = this.#buffer.subarray(separator + 4);
      }
      if (this.#buffer.length < this.#bodyLength) return;

      const body = this.#buffer.toString('utf8', 0, this.#bodyLength);
      this.#buffer = this.#buffer.subarray(this.#bodyLength);
      this.#bodyLength = undefined;
      this.#receive(JSON.parse(body));
    }
  }

  #receive(message) {
    if (message.id === undefined) {
      if (typeof message.method === 'string') {
        this.#onNotification?.(message.method, message.params);
      }
      return;
    }
    const pending = this.#pending.get(message.id);
    if (!pending) return;
    this.#pending.delete(message.id);
    clearTimeout(pending.timer);
    if (message.error) {
      const { message: description, code, data } = message.error;
      pending.reject(Object.assign(new Error(description), { code, data }));
    } else {
      pending.resolve(message.result);
    }
  }

  #fail(error) {
    this.#failure ??= error;
    for (const pending of this.#pending.values()) {
      clearTimeout(pending.timer);
      pending.reject(this.#failure);
    }
    this.#pending.clear();
    this.#buffer = Buffer.alloc(0);
  }

  async #shutdown() {
    try {
      await this.#request('shutdown', null, 1500);
      this.#write({ method: 'exit' });
    } catch {
      // Closing stdin gives an unresponsive server a chance to exit before the kill.
    }
    this.#child.stdin.end();
    const timer = setTimeout(() => this.#child.kill('SIGKILL'), 1500);
    try {
      return await this.#closed;
    } finally {
      clearTimeout(timer);
    }
  }
}

module.exports = { MagieLspClient };
