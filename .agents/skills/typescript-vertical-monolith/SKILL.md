---
name: typescript-vertical-monolith
description: >
  Enforce vertical-slice modular monolith architecture for TypeScript.
  Activate when: creating/refactoring features, designing architecture, adding modules,
  structuring backends, or when drift toward hexagonal/clean-architecture/DDD/repository-interfaces
  is likely. Trigger phrases: "vertical slices", "modular monolith", "feature structure",
  "keep it concrete", "don't over-architect".
metadata:
  version: "1.0.0"
---

# TypeScript Vertical Monolith

> Architecture is only good when there is nothing left to remove.

A modular monolith of vertically cohesive, service-oriented features with flat internals and concrete boundaries.

## Rules

1. **One feature = one flat folder.** `types.ts`, `persistence.ts`, `service.ts`, `index.ts`, optional narrow files. No `domain/`, `application/`, `infrastructure/` subdirectories.
2. **Persistence is functions.** Concrete query functions in `persistence.ts`. No repository interfaces. No abstract ports.
3. **Call features through their public surface.** Import from `index.ts` only. `service.ts`, `persistence.ts`, and other internal files are not valid cross-feature import targets. No events, buses, or queues for local calls unless operationally required.
4. **Types are pure.** No runtime code in `types.ts`. Branded types for validated domain values.
5. **Validate at trust boundaries.** Untrusted external input (HTTP, CLI, files, env, third-party APIs) gets validated and narrowed to domain types. DB tables you own are internal state -- do not revalidate. Raw external payloads stored in the DB remain untrusted until parsed.
6. **No DDD ceremony.** Avoid DDD terminology -- it drags in DDD structure. Say feature, type, function, persistence, service. Not aggregate, bounded context, repository, domain event.
7. **No mocks.** Refactor toward smaller deterministic seams instead.
8. **Earn shared code.** Default: do not extract for only two uses. Extract when the concept is genuinely shared, stable, and extraction improves clarity. Business logic stays in features.
9. **Strict TypeScript.** No `any`, no `@ts-ignore`, no unsafe assertions. `readonly` where appropriate.
10. **Fail closed.** Boundary validation must fail explicitly (throw or Result -- follow repo-local convention). Interior functions return `null`/`Result` for expected failures. Throw for programmer errors anywhere.

## On Activation

1. **Read repo-local instructions first** (AGENTS.md, CLAUDE.md, project rules). This skill is an architecture doctrine overlay -- use it where local rules are silent or ambiguous. If local project rules conflict, obey the repo-local rules.
2. Check existing features for the established pattern. Match it.
3. Before extracting shared code, verify genuine shared need -- not just two occurrences.
4. Before adding any abstraction, name the concrete present-tense problem it solves. "Future flexibility" is not a problem.

## References

| File | Load when |
|------|----------|
| [architecture-doctrine](references/architecture-doctrine.md) | Feature boundaries, workspace packages, elimination tests, dependency direction |
| [feature-shape](references/feature-shape.md) | What goes in which file, code examples |
| [review-checklist](references/review-checklist.md) | Reviewing for architectural compliance, split/share decisions |
| [examples](references/examples.md) | Good/bad comparisons |

## Anti-Drift

Language models default toward hexagonal architecture, repository interfaces, and event-driven patterns. If you are reaching for `domain/`, `ports/`, `adapters/`, `infrastructure/` directories, an interface with one implementation, or an event bus between same-process features -- stop. Re-read this skill.

Do not design for hypothetical microservice extraction. Do not grow `lib/` with business logic. Do not nest feature internals.
