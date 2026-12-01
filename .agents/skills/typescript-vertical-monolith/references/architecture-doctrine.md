# Architecture Doctrine

## Definitions

**Modular monolith:** Single deployment. Features as the unit of cohesion. Shared infrastructure. Direct function calls between features. Not a stepping stone to microservices. Not DDD with a different name.

**Vertical cohesion:** Everything a feature needs lives in its directory. Delete the directory, cleanly remove the capability. If removal requires hunting through `services/`, `repositories/`, `models/` layers, the code is not vertically cohesive.

**Service-oriented feature:** Each feature exposes capability through `index.ts`. `service.ts` organizes business logic internally -- other features import from `index.ts`, not `service.ts` directly. "Service" means concrete exported functions with explicit parameters -- not service classes, not DI-container ceremony, not abstraction layers built around injection frameworks.

## Elimination Test

Before adding any structural element, it must survive this:

| Element | Survives when | Does not survive when |
|---------|--------------|----------------------|
| Interface | 2+ real implementations exist now | One implementation, no concrete plan for another |
| Event/message | Operational need: retry, background processing, rate limiting, fan-out | "Decoupling" between features in the same process |
| Shared module in `lib/` | Multiple features use it, concept is stable, extraction improved clarity | Only 1-2 features use it, concept is still evolving, or it contains business logic |
| Wrapper/adapter | Wrapped API is unstable or hostile, wrapper materially improves ergonomics | Wrapped thing is already ergonomic (e.g., wrapping a query builder in a repository class) |
| Abstract base class | Genuine shared behavior across implementations | "Shared behavior" is one method, or subclasses override most of it |
| Validation layer | Untrusted input (HTTP, CLI, file, env, third-party API, raw external payloads stored in DB) | Interior data: own DB tables, already-typed domain objects |

If you cannot name the concrete present-tense problem the element solves, do not add it.

## Dependencies

Features call each other through `index.ts` only. `service.ts`, `persistence.ts`, and other internal files are not valid cross-feature import targets. This keeps cross-feature imports compatible with package boundaries enforced via the `exports` field.

`lib/` flows one way: features import from `lib/`, never the reverse.

Circular dependencies mean one of: merge the features, extract the shared concept, or remove one dependency direction. Do not solve with events or interfaces.

## When to Split a Feature

| Split when | Do not split when |
|-----------|------------------|
| `service.ts` > ~500-800 lines and logic clusters into distinct concerns | Types file is large (that is fine) |
| Two capabilities that change independently | Persistence is complex but unified |
| Conditional logic switching on fundamentally different operations | You want smaller files for aesthetics |
| Two people regularly need to change different parts simultaneously | Logic is complex but cohesive |

Split into vertical slices, not layers.

## When to Create Workspace Packages

Promote a folder to a workspace package when:

| Trigger | What it buys |
|---------|-------------|
| Internals must be compiler-enforced private | `exports` field in `package.json` makes internal files unimportable |
| Heavy dependency should not leak transitively | Package isolates large transitive deps from other features |
| Build caching benefits from package-level isolation | Large feature gets independent incremental builds |

Stay as a folder when the feature is small/medium, convention-only boundary suffices, and there are no unusual dependency needs.

Start as a folder. Most features stay as folders.
