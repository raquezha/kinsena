const test = require('node:test');
const assert = require('node:assert/strict');
const { serverOrigin, newest } = require('./policy.cjs');
test('only HTTPS origins and loopback development', () => {
  assert.equal(serverOrigin('https://example.com/'), 'https://example.com');
  assert.equal(serverOrigin('http://localhost:8080'), 'http://localhost:8080');
  for (const url of ['http://example.com', 'file:///etc', 'https://user:password@example.com',
    'https://example.com/x','https://example.com/?x','https://example.com/#x','javascript:alert()'])
    assert.throws(() => serverOrigin(url));
});
test('desktop releases are separate from server and prerelease tags', () => {
  const tags = [{tag_name:'v9.9.9'}, {tag_name:'desktop-v2.0.0',prerelease:true}];
  assert.match(newest(tags,'0.1.0'), /No desktop/);
  tags.push({tag_name:'desktop-v0.10.1'}, {tag_name:'desktop-v0.2.2'});
  assert.match(newest(tags,'0.9.0'), /0.10.1 available/);
  assert.match(newest(tags,'0.10.1'), /current/);
});
