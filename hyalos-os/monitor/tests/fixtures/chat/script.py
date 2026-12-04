from hyalos import task

# The test-only chat task (docs/plans/hyalos-kernel-connectors, Slice 8): one closed question, one
# post through effect kind 1, then the result. It reads no data record.

ready = task.ask.ready("Is the weekly summary ready to send?")
summary = b"weekly summary: ready\n" if ready else b"weekly summary: not ready\n"
task.chat.post(summary)
task.finish("ok")
