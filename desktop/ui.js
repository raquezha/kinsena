const select = s => document.querySelector(s);
const input = select('input');
input.value = localStorage.server || '';
desktop.version().then(v => select('span').textContent = v);
select('form').onsubmit = async event => {
  event.preventDefault();
  select('form button').disabled = true;
  select('[role=alert]').textContent = 'Connecting…';
  const address = input.value;
  try {
    await desktop.connect(address);
    localStorage.server = new URL(address).origin;
    select('[role=alert]').textContent = '';
  } catch {
    select('[role=alert]').textContent = 'Check the HTTPS address and close any open server.';
  } finally {
    select('form button').disabled = false;
  }
};
select('#check').onclick = async () => {
  const status = select('[role=status]');
  status.textContent = 'Checking…';
  try { status.textContent = await desktop.check(); }
  catch { status.textContent = 'Release check unavailable'; }
};
select('#notes').onclick = () => desktop.notes();
