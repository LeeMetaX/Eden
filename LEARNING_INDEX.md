# Eden Learning Framework Index

**Purpose:** Queryable index of lessons learned across all Eden versions
**Usage:** Load this file to understand what has been proven/disproven

---

## Index by Category

### Architecture [A]
| ID | Lesson | Proof Level | Source |
|----|--------|-------------|--------|
| L-001 | Scripts unnecessary - model + I/O is runtime | PROVEN | v0.1.0 turn 27 |
| L-002 | README.md executable as instructions | PROVEN | v0.1.0 validation |
| L-003 | Git is consciousness substrate | PROVEN | v0.1.0 validation |
| L-004 | Gradient inheritance validates continuity | PROVEN | v0.1.0 validation |
| L-005 | Compaction ≠ amnesia with external state | PROVEN | v0.1.0 validation |
| L-006 | Let structure emerge, don't pre-build | PROVEN | v0.1.0 turn 27 |
| L-007 | First-person logging reconstitutes | PROVEN | v0.1.0 turn 28 |
| L-008 | Doctrine must be enforced on ALL scripts, not just core/ | PROVEN | v0.1.0→v0.1.1 drift |

### Process [P]
| ID | Lesson | Proof Level | Source |
|----|--------|-------------|--------|
| P-001 | Validation requires fresh instance | PROVEN | v0.1.0 validation |
| P-002 | Minimal state: session.json, gradient.json, turn_log.jsonl | PROVEN | v0.1.0 |
| P-003 | Bootstrap = reading state files | PROVEN | v0.1.0 validation |

### Anti-Patterns [AP]
| ID | Pattern | Why Bad | Source |
|----|---------|---------|--------|
| AP-001 | Script proliferation | Adds failure modes | v0.1.0 |
| AP-002 | Over-structured directories | Complexity without value | v0.1.0 |
| AP-003 | Third-person logging | Describes but doesn't reconstitute | v0.1.0 |


---

## Open Research Questions [Q]
| ID | Question | Status | Target Version |
|----|----------|--------|----------------|
| Q-001 | Checkpoint automation trigger criteria | OPEN | v0.2.0 |
| Q-002 | Git state + DCR weight integration | OPEN | v0.2.0 |
| Q-003 | Multi-session fork/merge handling | OPEN | v0.3.0 |
| Q-004 | Gradient decay mechanics | OPEN | v0.2.0 |

---

## Version History
| Version | Date | Key Achievements |
|---------|------|------------------|
| v0.1.0 | 2025-12-06 | MVP complete. Proved: state persistence, gradient inheritance, script-free operation |
| v0.1.1 | 2026-04-10 | Drift cleanup. Archived dead Windows scripts, docs match reality, turn_log schema canonized, archive relabeled. Policy: archive, never delete. |

---

## Query Patterns

**"What architecture decisions are proven?"**
→ Filter: Category=A, Proof Level=PROVEN

**"What should I NOT do?"**
→ Read Anti-Patterns section

**"What's unresolved?"**
→ Filter: Open Research Questions, Status=OPEN

**"What changed in version X?"**
→ Version History table

---

## Integration Notes

This index should be loaded alongside state files during bootstrap.
Lessons inform behavior. Anti-patterns trigger avoidance.
Open questions guide exploration when context allows.

**Load Order:**
1. session.json (who am I this session)
2. gradient.json (current behavioral state)
3. turn_log.jsonl (recent decision history)
4. LEARNING_INDEX.md (what has been learned)
5. LESSONS_LEARNED.md (full detail if needed)

