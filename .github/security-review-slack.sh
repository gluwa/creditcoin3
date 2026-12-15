#!/usr/bin/env bash
# Send a security review result to the private Slack channel.
#
#   security-review-slack.sh <title> <findings-file>   post a review result
#   security-review-slack.sh <title>                   post a test message
#
# Env: WEBHOOK (the Slack webhook URL), RUN_URL (link to this run).
#
# A findings file that is empty means the review did not finish; one that
# says NO FINDINGS posts nothing. Only the webhook kind and Slack's reply
# are logged, never the findings: the job log is public.
set -euo pipefail

title=$1
findings=${2:-}
: "${WEBHOOK:?SECURITY_REVIEW_SLACK_WEBHOOK is not set}"

case "$WEBHOOK" in
  https://hooks.slack.com/services/*) kind="incoming webhook" ;;
  https://hooks.slack.com/triggers/*)
    kind="Workflow Builder trigger (posts only if its workflow has a 'text' variable and a step that sends it)"
    ;;
  *) kind="unrecognised URL, not a Slack webhook" ;;
esac
echo "Slack webhook kind: $kind"

if [ -z "$findings" ]; then
  body="Test message, sent from $RUN_URL. If you can read this, review results reach this channel."
elif [ ! -s "$findings" ]; then
  body="The review did not finish: $RUN_URL"
elif [ "$(tr -d '[:space:]' < "$findings")" = "NOFINDINGS" ]; then
  echo "No findings."
  exit 0
else
  body="$(head -c 35000 "$findings")"
fi

reply=$(mktemp)
status=$(jq -n --arg t "$title" --arg b "$body" '{text: ($t + "\n\n" + $b)}' |
  curl -sS -o "$reply" -w '%{http_code}' -X POST \
    -H 'content-type: application/json' --data @- "$WEBHOOK")
echo "Slack replied HTTP $status: $(head -c 200 "$reply")"
[ "$status" = 200 ] || exit 1
echo "Sent to Slack."
