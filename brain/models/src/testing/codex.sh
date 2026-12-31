version='codex-cli 0.180.0'
features='shell_tool stable true
plugins stable true
web_search_request stable true
fast_mode stable true
unbounded_connection_retries stable true'
servers='[{"name":"demo-server","enabled":true},{"name":"already_off","enabled":false}]'
login='Logged in using ChatGPT'
hello='{"result":{}}'
account='{"type":"chatgpt","planType":"plus"}'
page='{"result":{"data":[{"name":"demo-server","tools":{}}],"nextCursor":"p2"}}'
last_page='{"result":{"data":[{"name":"already_off","tools":{}}],"nextCursor":null}}'
limits='{"result":{"rateLimits":{}}}'
is_at=''
[ -f "$seen/settings" ] && . "$seen/settings"
[ "$*" = --version ] && { printf '%s\n' "$version"; exit; }
printf '%s\n' "$*" >> "$seen/runs"
case "$*" in
  *'features list') printf '%s\n' "$features"; exit ;;
  *'mcp list --json') printf '%s\n' "$servers"; exit "${servers_fail:-0}" ;;
  'login status') printf '%s\n' "$login"; exit "${login_fail:-0}" ;;
esac
printf '%s\n' "$$" >> "$seen/pids"
hear() { IFS= read -r line && printf '%s\n' "$line" >> "$seen/messages"; }
answer() { printf '%s\n' "{\"id\":$id,${1#?}"; }
note() { printf '%s\n' "{\"method\":\"$1\",\"params\":{\"threadId\":\"$thread\",${2#?}}"; }
ask() { printf '%s\n' "{\"id\":$1,\"method\":\"$2\",\"params\":{\"threadId\":\"$thread\",${3#?}}"; }
lines() { ask "$1" item/tool/call "{\"callId\":\"$2\",\"tool\":\"dardo_commands\",\"arguments\":{\"lines\":$3}}"; hear; }
wait_for() { for _ in $(seq 3000); do [ -e "$seen/$1" ] && return; sleep 0.01; done; }
chat() { note item/agentMessage/delta "{\"delta\":\"$1\"}"; }
finish() { note turn/completed '{"turn":{"id":"U","status":"completed"}}'; }
interrupted() { hear; note turn/completed '{"turn":{"id":"U","status":"interrupted"}}'; }
threads=0
while hear; do
  id=${line#*\"id\":}
  id=${id%%[,\}]*}
  case "$line" in
    *'"method":"initialize"'*) answer "$hello" ;;
    *'"method":"account/read"'*) answer "{\"result\":{\"account\":$account}}" ;;
    *'"method":"account/rateLimits/read"'*) answer "$limits" ;;
    *'"method":"mcpServerStatus/list"'*'"cursor"'*) answer "$last_page" ;;
    *'"method":"mcpServerStatus/list"'*) answer "$page" ;;
    *'"method":"thread/start"'*)
      threads=$((threads + 1))
      answer "{\"result\":{\"thread\":{\"id\":\"thr_$threads\"}}}"
      ;;
    *'"method":"turn/start"'*)
      thread=${line#*\"threadId\":\"}
      thread=${thread%%\"*}
      answer '{"result":{"turn":{"id":"U"}}}'
      note turn/started '{"turn":{"id":"U"}}'
      TURN
      ;;
  esac
done
eval "$is_at"
echo "$$" >> "$seen/ended"
