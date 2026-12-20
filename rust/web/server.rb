# Sidekick web server with login (v1.2, BSD 8.4, TRD 14.3/14.4). Started by `sidekick watch` only when web.login is
# true; otherwise the static httpd keeps serving state/web/. Stdlib only (WEBrick ships with macOS Ruby 2.6).
# Usage: ruby server.rb <port> <state dir> <sidekick cli> <index.html>
require 'webrick'
require 'json'
require 'securerandom'
require 'open3'
require 'time'
require 'etc'
require 'uri'

PORT, ST, SK, INDEX = ARGV
USER = ENV['SIDEKICK_WEB_USER'] || Etc.getpwuid(Process.uid).name
DSCL = ENV['SIDEKICK_DSCL'] || '/usr/bin/dscl'   # tests only; same account either way (TRD 14.4 butir 2)
IDLE = (ENV['SIDEKICK_WEB_IDLE'] || '30').to_i * 60
ABS = 12 * 3600
FAILS = File.join(ST, 'watch', 'login-fails')
DENIED = File.join(ST, 'watch', 'denied-last')
WINDOW = 15 * 60
LIMIT = 5
SESSIONS = {}   # token => {user, csrf, born, seen}; memory only: a restart logs everyone out
LOCK = Mutex.new
ACT = Mutex.new  # one board action at a time

def log_action(h)
  line = { ts: Time.now.iso8601, via: 'web', actor: h.delete(:actor) || 'unknown', result: nil, chars: 0 }.merge(h)
  File.open(File.join(ST, 'actions.jsonl'), 'a', 0o600) { |f| f.puts(JSON.generate(line)) }
end

# BSD 8.5: at most one login-denied line a minute, so a flood cannot push older lines out of the log.
def log_denied(req)
  u = tailnet(req)
  LOCK.synchronize do
    now = Time.now.to_i
    return if (File.read(DENIED).to_i rescue 0) > now - 60
    File.write(DENIED, now.to_s)
    log_action(actor: u.empty? ? 'unknown' : u, action: 'login-denied')
  end
end

def fails_recent
  now = Time.now.to_i
  (File.read(FAILS).split.map(&:to_i) rescue []).select { |t| now - t < WINDOW }
end

def locked_for
  f = fails_recent
  f.size >= LIMIT ? WINDOW - (Time.now.to_i - f.min) : 0
end

def add_fail
  f = fails_recent << Time.now.to_i
  File.write(FAILS, f.join("\n") + "\n")
  File.chmod(0o600, FAILS)
end

def reply(res, code, body = nil, extra = {})
  res.status = code
  res['Cache-Control'] = 'no-store'
  res['Content-Security-Policy'] = "frame-ancestors 'none'"
  res['X-Content-Type-Options'] = 'nosniff'
  extra.each { |k, v| res[k] = v }
  return unless body
  res['Content-Type'] = 'application/json'
  res.body = JSON.generate(body)
end

def session_of(req)
  c = req.cookies.find { |k| k.name == '__Host-sidekick' }
  return nil unless c
  LOCK.synchronize do
    s = SESSIONS[c.value]
    return nil unless s
    now = Time.now.to_i
    if now - s[:seen] > IDLE || now - s[:born] > ABS
      SESSIONS.delete(c.value)
      return nil
    end
    s[:seen] = now
    s.merge(token: c.value)
  end
end

# Tailscale serve adds this header for tailnet traffic and strips it from outside (TRD 14.2 butir 13).
def tailnet(req)
  req['Tailscale-User-Login'].to_s
end
def same_origin?(req)
  o = req['Origin']
  return false unless o
  host = req['X-Forwarded-Host'] || req['Host']
  URI(o).host && "#{URI(o).host}#{URI(o).port.to_s =~ /\A(80|443)\z/ ? '' : ":#{URI(o).port}"}" == host.to_s.sub(/:(80|443)\z/, '')
rescue URI::Error
  false
end

def json_body(req)
  return nil unless req.content_type.to_s.start_with?('application/json')
  return nil if req.body.to_s.bytesize > 8192
  j = JSON.parse(req.body.to_s)
  j.is_a?(Hash) ? j : nil
rescue JSON::ParserError
  nil
end

# nil = already answered with an error
def post_guard(req, res, need_session: true)
  if tailnet(req).empty? || !same_origin?(req)
    log_denied(req)
    reply(res, 403, { error: 'tailnet only' })
    return nil
  end
  s = nil
  if need_session
    s = session_of(req)
    unless s && req['X-Sidekick-CSRF'] == s[:csrf]
      reply(res, s ? 403 : 401, { error: s ? 'csrf' : 'login' })
      return nil
    end
  end
  b = json_body(req)
  unless b
    reply(res, 400, { error: 'body' })
    return nil
  end
  [s, b]
end

srv = WEBrick::HTTPServer.new(BindAddress: '127.0.0.1', Port: PORT.to_i, DoNotReverseLookup: true,
                              AccessLog: [], Logger: WEBrick::Log.new($stderr, WEBrick::Log::WARN))

srv.mount_proc('/') do |req, res|
  next reply(res, 404, { error: 'not found' }) unless req.path == '/' || req.path == '/index.html'
  next reply(res, 405) unless req.request_method == 'GET'
  reply(res, 200)
  res['Content-Type'] = 'text/html; charset=utf-8'
  res.body = File.read(INDEX)
end

srv.mount_proc('/session') do |req, res|
  next reply(res, 405) unless req.request_method == 'GET'
  s = session_of(req)
  reply(res, 200, s ? { user: s[:user], csrf: s[:csrf] } : { user: nil })
end

srv.mount_proc('/login') do |req, res|
  next reply(res, 405) unless req.request_method == 'POST'
  g = post_guard(req, res, need_session: false) or next
  b = g[1]
  who = tailnet(req)
  if (wait = locked_for) > 0
    log_action(actor: who, action: 'login-locked')
    next reply(res, 429, { error: 'locked' }, 'Retry-After' => wait.to_s)
  end
  u = b['user'].to_s
  pw = b['password'].to_s
  next reply(res, 400, { error: 'body' }) if pw.empty? || pw.bytesize > 128 || pw.include?("\n")
  ok = false
  if u == USER
    # Password only on stdin, never argv/env/log; no controlling terminal (T-19).
    _, _, st = Open3.capture3(DSCL, '.', '-authonly', u, stdin_data: "#{pw}\n", pgroup: true)
    ok = st.success?
  end
  pw = nil
  unless ok
    add_fail
    log_action(actor: who, action: 'login-failed')
    next reply(res, 401, { error: 'wrong' })
  end
  tok = SecureRandom.hex(32)
  now = Time.now.to_i
  LOCK.synchronize { SESSIONS[tok] = { user: u, csrf: SecureRandom.hex(32), born: now, seen: now } }
  log_action(actor: who, action: 'login')
  reply(res, 204, nil, 'Set-Cookie' => "__Host-sidekick=#{tok}; Path=/; Secure; HttpOnly; SameSite=Strict")
end

srv.mount_proc('/logout') do |req, res|
  next reply(res, 405) unless req.request_method == 'POST'
  g = post_guard(req, res) or next
  s = g[0]
  LOCK.synchronize { SESSIONS.delete(s[:token]) }
  log_action(actor: tailnet(req), action: 'logout')
  reply(res, 204, nil, 'Set-Cookie' => '__Host-sidekick=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0')
end

srv.mount_proc('/board.json') do |req, res|
  next reply(res, 405) unless req.request_method == 'GET'
  next reply(res, 401, { error: 'login' }) unless session_of(req)
  reply(res, 200)
  res['Content-Type'] = 'application/json'
  res.body = (File.read(File.join(ST, 'board.json')) rescue '{"cards":[]}')
end

CODE = { 0 => 200, 1 => 502, 2 => 400, 4 => 409 }.freeze
srv.mount_proc('/action') do |req, res|
  next reply(res, 405) unless req.request_method == 'POST'
  g = post_guard(req, res) or next
  b = g[1]
  a = b['action'].to_s
  if a == 'switch'
    # Budi 08-12: worker switch from the phone. Same CLI as the app; a worker's CLI refuses (role host) = 400.
    w = b['worker'].to_s
    to = b['to'].to_s
    next reply(res, 400, { error: 'worker' }) unless w.match?(/\A[a-z0-9-]{1,40}\z/) && %w[on off].include?(to)
    _, _, st = ACT.synchronize { Open3.capture3(SK, 'switch', w, to) }
    r = st.success? ? to : 'failed'
    log_action(actor: tailnet(req), action: 'switch', id: w, result: r)
    next reply(res, st.success? ? 200 : CODE.fetch(st.exitstatus, 502), { result: r })
  end
  id = b['id'].to_s
  next reply(res, 400, { error: 'action' }) unless %w[answer resume close].include?(a)
  next reply(res, 400, { error: 'id' }) unless id.match?(/\Ahermes-kanban:t_[a-z0-9]{1,32}\z/)
  text = b['text'].to_s
  next reply(res, 400, { error: 'text' }) if (a == 'resume' && !text.empty?) || text.length > 2000
  out, st = ACT.synchronize do
    env = { 'SIDEKICK_VIA' => 'web', 'SIDEKICK_ACTOR' => tailnet(req) }
    o, _, s = Open3.capture3(env, SK, 'board', a, id, '--json', stdin_data: text)
    [o, s]
  end
  r = (JSON.parse(out)['result'] rescue 'failed')
  code = r == 'no-hermes' ? 503 : CODE.fetch(st.exitstatus, 502)
  reply(res, code, { result: r })
end

trap('TERM') { srv.shutdown }
trap('INT') { srv.shutdown }
srv.start
