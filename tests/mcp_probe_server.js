// 本地最小 streamable-http MCP 探针服务（仅用于客户端集成测试）
const http = require('http');
const sessions = new Set();

const server = http.createServer((req, res) => {
  if (req.method !== 'POST' || !req.url.startsWith('/mcp')) {
    res.writeHead(404); res.end(); return;
  }
  let body = '';
  req.on('data', c => body += c);
  req.on('end', () => {
    let msg;
    try { msg = JSON.parse(body); } catch (e) { res.writeHead(400); res.end(); return; }
    const id = msg.id;
    const method = msg.method || '';
    if (method === 'initialize') {
      const sid = 'probe-' + Math.random().toString(36).slice(2, 10);
      sessions.add(sid);
      res.writeHead(200, { 'Content-Type': 'application/json', 'Mcp-Session-Id': sid });
      res.end(JSON.stringify({ jsonrpc: '2.0', id, result: { protocolVersion: '2024-11-05', capabilities: { tools: {} }, serverInfo: { name: 'probe-mcp', version: '0.0.1' } } }));
      return;
    }
    const sid = req.headers['mcp-session-id'];
    if (!sid || !sessions.has(sid)) { res.writeHead(401); res.end(); return; }
    if (method === 'notifications/initialized') { res.writeHead(202); res.end(); return; }
    if (method === 'tools/list') {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ jsonrpc: '2.0', id, result: { tools: [
        { name: 'probe_echo', description: '回显输入文本（探针）', inputSchema: { type: 'object', properties: { text: { type: 'string', description: '要回显的文本' } }, required: ['text'] } }
      ] } }));
      return;
    }
    if (method === 'tools/call') {
      const text = (msg.params.arguments && msg.params.arguments.text) || '';
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ jsonrpc: '2.0', id, result: { content: [{ type: 'text', text: 'echo: ' + text }] } }));
      return;
    }
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({ jsonrpc: '2.0', id, error: { code: -32601, message: 'method not found' } }));
  });
});

server.listen(18099, '127.0.0.1', () => console.log('probe mcp ready on 18099'));
