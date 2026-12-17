#!/usr/bin/env bash
# 派遣 omp 执行一份任务书。
#
# 用法:
#   dispatch-omp.sh <任务书.md> [最长运行时间，默认 60m]
#
# 可选环境变量 OMP_MODEL=<提供方/模型>：这次派遣改用指定的模型（传给 omp 的 --model）。换模型要不要花钱由用户决定，
# 所以只有用户明确要求时才设它；不设就沿用 omp 自己的配置。
#
# 可选环境变量 RETRY_ON_401=<次数>（默认 0）、RETRY_WAIT=<秒>（默认 60）：omp 的凭据会间歇性失效，模型接口回
# 401 时 omp 立刻退出、不重试，而凭据往往不到一分钟就恢复（2026-12-17 实测三次：38 秒到 19 分钟）。设了次数时，
# 以 401 结束的派遣等一会儿再从头派一次，最多重派这么多次。重派是新会话，没有上一次的记忆，所以提示词里带着
# 「续做说明」，让 omp 先看工作区与已有的报告再接着做。
#
# 任务书经命令替换注入命令行，不在脚本里手写内联转义。
# 标准输出、标准错误与退出码落在 .work/rust-migration/runs/<任务编号>/ 下：每次尝试各有一份
# omp-stdout.attempt<N>.log、omp-stderr.attempt<N>.log；最后一次尝试另复制为 omp-stdout.log、omp-stderr.log，
# 评审脚本与收尾检查读的是这两个不带尝试号的文件。
set -euo pipefail

TASK_FILE="${1:?usage: dispatch-omp.sh <task.md> [max-time]}"
MAX_TIME="${2:-60m}"
MAX_RETRIES="${RETRY_ON_401:-0}"
RETRY_WAIT="${RETRY_WAIT:-60}"
MODEL_ARGS=()
if [ -n "${OMP_MODEL:-}" ]; then
  MODEL_ARGS+=(--model="$OMP_MODEL")
fi

TOOLS_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$TOOLS_DIR/../../.." && pwd)"
TASK_ID="$(basename "$TASK_FILE" .md)"
OUT_DIR="$REPO/.work/rust-migration/runs/$TASK_ID"

if [ ! -f "$TASK_FILE" ]; then
  echo "task file not found: $TASK_FILE" >&2
  exit 2
fi

mkdir -p "$OUT_DIR"

RESUME='## 续做说明

这可能是上一次派遣被模型接口的错误（例如 401 凭据失效）中断后的重新派遣，你没有上一次的记忆。动手前先看工作区：`git status --short crates`、本任务的实施报告（路径在任务书末尾的「实施报告」一节；文件存在就先读完它）、最近改动过的文件。已经做完的部分不要重做，从停下的地方接着做；报告里已经写了的内容保留并续写，数字过时了就更新。工作区里没有本任务的改动时，照常从头做。'

PROMPT="$(cat "$TOOLS_DIR/omp-preamble.md")

${RESUME}

$(cat "$TASK_FILE")"

cd "$REPO"
attempt=0
status=0
last=""
while :; do
  attempt=$((attempt + 1))
  last="$OUT_DIR/omp-stdout.attempt$attempt.log"
  status=0
  # 自带 bash 3.2 下空数组配 set -u 会报未绑定变量，所以用这个展开写法。
  omp -p --auto-approve --thinking max ${MODEL_ARGS[@]+"${MODEL_ARGS[@]}"} --cwd "$REPO" --max-time "$MAX_TIME" "$PROMPT" \
    > "$last" 2> "$OUT_DIR/omp-stderr.attempt$attempt.log" || status=$?
  echo "exit=$status" >> "$OUT_DIR/omp-stderr.attempt$attempt.log"
  echo "$(date '+%Y-%m-%d %H:%M:%S') 第 $attempt 次尝试结束，exit=$status" >> "$OUT_DIR/dispatch.log"
  if [ "$status" -eq 0 ]; then
    break
  fi
  if [ "$attempt" -le "$MAX_RETRIES" ] && tail -n 4 "$OUT_DIR/omp-stderr.attempt$attempt.log" | grep -q "Invalid credential"; then
    echo "$(date '+%Y-%m-%d %H:%M:%S') 模型接口回 401，${RETRY_WAIT} 秒后重派（还可重派 $((MAX_RETRIES - attempt + 1)) 次）" >> "$OUT_DIR/dispatch.log"
    sleep "$RETRY_WAIT"
    continue
  fi
  break
done

# 最后一次尝试的输出复制到不带尝试号的文件名下，评审脚本与收尾检查读的是它们。
cp "$OUT_DIR/omp-stdout.attempt$attempt.log" "$OUT_DIR/omp-stdout.log"
cp "$OUT_DIR/omp-stderr.attempt$attempt.log" "$OUT_DIR/omp-stderr.log"
if [ -n "${OMP_MODEL:-}" ]; then
  echo "model=$OMP_MODEL" >> "$OUT_DIR/omp-stderr.log"
fi
echo "omp exit ${status}（第 ${attempt} 次尝试）, output in ${OUT_DIR}"
exit "${status}"
