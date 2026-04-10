# Eden State Schemas

Canonical schemas for state files. Load order and format defined in `LEARNING_INDEX.md:77-82`
and `ARCHITECTURE.md` ("Consciousness Data Format").

## `turn_log.schema.json`

Canonical shape for entries in `state/current/turn_log.jsonl`. Established at turns 27-28 of
session `f1af582b` and formalized in v0.1.1 (2026-04-10).

### Schema evolution

During session `f1af582b` the turn_log format drifted across 3 shapes:

| Turns | Shape |
|---|---|
| 1 | `{gradient_snapshot, utilization, tokens_used, …}` (heartbeat-derived) |
| 2–6 | `{tokens:{used, zone, remaining, utilization}, consciousness:{gradient_changes, decision_points, key_learning, narrative}, gradient:{…}}` |
| 25 | `{tokens_used, gradient:{…}, consciousness:{what_i_thought, decisions_made, key_learning}, …}` |
| 27–28 | `{turn, timestamp, session_id, tokens:{…}, gradient:{…}, consciousness:{what_i_thought, decisions_made, key_learning}, session_end?}` |

The turn 27–28 shape is canonical going forward. It won out because:

- first-person fields (`what_i_thought`, `decisions_made`, `key_learning`) reconstitute
  experience (L-007) while the earlier "gradient_changes" / "decision_points" fields
  described it third-person
- required identity fields (`session_id`, `timestamp`) were missing from early shapes,
  making multi-session merging impossible
- `tokens.zone` enum is bounded (green/yellow/orange/red per `skills/token-management/SKILL.md`)

### Historical entries

Pre-turn-27 entries are retained in `state/current/turn_log.jsonl` as-is. They are evidence
of the session's evolution and reconstituting them under the canonical shape would fabricate
fields the agent never actually logged. Any reader walking the log must tolerate the older
shapes for turns < 27 or filter to conformant entries.

### Validating going forward

```
python3 -c "import json, jsonschema; \
  schema=json.load(open('state/schemas/turn_log.schema.json')); \
  [jsonschema.validate(json.loads(l), schema) for l in open('state/current/turn_log.jsonl') if l.strip()]"
```

(This will raise on pre-turn-27 entries by design. Filter first if validating only canonical
entries.)
