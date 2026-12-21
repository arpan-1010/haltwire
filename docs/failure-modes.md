# Failure modes

| Failure | Observed behaviour | Still missing |
|---|---|---|
| Guardian down | Vault stays unpaused. Guardian pauses after restart. | Late: the attack already succeeded. |
| Watcher down | Guardian warns after the heartbeat goes stale, then announces recovery. Missed blocks are processed and the guardian pauses late. | No pause during the outage. |
| RPC hung | Same warnings. Watcher catches up on resume. | No detection during the outage. |
| Guardian has no gas | Pause fails after 3 attempts and is logged as failed. The alert is retried every 5 s until the guardian is funded or the daily limit is reached. | After the daily limit the alert is dropped. Each retry sends a Discord message, which is noisy. |
