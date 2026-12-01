#!/usr/bin/env bash
set -Eeuo pipefail

usage() {
  echo "Usage: $0 INSTANCE_ID IMAGE_URI ECR_REPOSITORY SERVICE HEALTH_PATH" >&2
  exit 2
}

[[ $# -eq 5 ]] || usage
instance_id=$1
image_uri=$2
repository=$3
service=$4
health_path=$5
: "${AWS_REGION:?AWS_REGION must be set}"
: "${AWS_ACCOUNT_ID:?AWS_ACCOUNT_ID must be set}"
: "${RUNNER_TEMP:?RUNNER_TEMP must be set}"

if [[ ! $instance_id =~ ^i-[0-9a-f]{8,17}$ ]]; then
  echo "Invalid EC2 instance ID" >&2
  exit 2
fi
if [[ $image_uri != "${AWS_ACCOUNT_ID}.dkr.ecr.${AWS_REGION}.amazonaws.com/${repository}:"* ]]; then
  echo "Image URI must reference the configured account, region, and repository" >&2
  exit 2
fi
case "$service" in
  codeskill-backend|codeskill-frontend) ;;
  *) echo "Unsupported systemd service: $service" >&2; exit 2 ;;
esac
if [[ ! $health_path =~ ^/[a-zA-Z0-9/_-]*$ ]]; then
  echo "Invalid local health path" >&2
  exit 2
fi

cat > "$RUNNER_TEMP/codeskill-remote-deploy.sh" <<'REMOTE_SCRIPT'
#!/usr/bin/env bash
set -Eeuo pipefail
image_uri=$1
repository=$2
service=$3
health_path=$4
region=$5
account_id=$6
registry="${account_id}.dkr.ecr.${region}.amazonaws.com"
unit_path="/etc/systemd/system/${service}.service"

[[ -f "$unit_path" ]]
old_image="$(python3 - "$unit_path" "${registry}/${repository}:" <<'PY'
import re
import sys
from pathlib import Path

unit_path, prefix = sys.argv[1:]
unit_text = Path(unit_path).read_text()
images = re.findall(re.escape(prefix) + r"[^\s\\]+", unit_text)
print(images[-1] if images else "")
PY
)"
[[ -n "$old_image" ]]

aws ecr get-login-password --region "$region" \
  | docker login --username AWS --password-stdin "$registry"
docker pull "$image_uri"
backup_path="$(mktemp)"
cp -p "$unit_path" "$backup_path"
rollback() {
  exit_code=$?
  if [[ $# -gt 0 ]]; then
    exit_code=$1
  fi
  trap - ERR
  cp -p "$backup_path" "$unit_path"
  systemctl daemon-reload
  systemctl restart "$service" || true
  rm -f "$backup_path"
  exit "$exit_code"
}
trap rollback ERR

sed -i "s|${old_image}|${image_uri}|g" "$unit_path"
systemctl daemon-reload
systemctl restart "$service"
# Backend and frontend expose their readiness endpoints on different local ports.
if [[ "$service" == "codeskill-backend" ]]; then
  health_url="http://127.0.0.1:5001${health_path}"
else
  health_url="http://127.0.0.1:3000${health_path}"
fi
for attempt in {1..40}; do
  if curl --fail --silent --show-error "$health_url" >/dev/null 2>&1; then
    trap - ERR
    rm -f "$backup_path"
    echo "${service} is healthy with ${image_uri}"
    exit 0
  fi
  sleep 3
done

echo "${service} did not pass local readiness at ${health_url}" >&2
rollback 1
REMOTE_SCRIPT

remote_script_b64=$(base64 < "$RUNNER_TEMP/codeskill-remote-deploy.sh" | tr -d '\n')
remote_command="printf '%s' '${remote_script_b64}' | base64 -d | bash -s -- '${image_uri}' '${repository}' '${service}' '${health_path}' '${AWS_REGION}' '${AWS_ACCOUNT_ID}'"
parameters=$(jq -cn --arg command "$remote_command" '{commands: [$command]}')
command_id=$(aws ssm send-command \
  --document-name AWS-RunShellScript \
  --instance-ids "$instance_id" \
  --parameters "$parameters" \
  --timeout-seconds 900 \
  --comment "CodeSkill deployment ${GITHUB_SHA:-manual}" \
  --query 'Command.CommandId' \
  --output text)

echo "Started deployment command ${command_id} on ${instance_id}"
for attempt in {1..180}; do
  invocation=$(aws ssm get-command-invocation \
    --command-id "$command_id" \
    --instance-id "$instance_id" \
    --output json 2>/dev/null || true)
  status=$(jq -r '.Status // empty' <<< "$invocation")
  case "$status" in
    Success)
      jq -r '.StandardOutputContent // empty' <<< "$invocation"
      exit 0
      ;;
    Failed|TimedOut|Cancelled|Cancelling)
      jq -r '.StandardOutputContent // empty, .StandardErrorContent // empty' <<< "$invocation" >&2
      echo "Deployment command ended with status: ${status}" >&2
      exit 1
      ;;
    *)
      sleep 5
      ;;
  esac
done

echo "Timed out waiting for SSM command ${command_id}" >&2
exit 1
