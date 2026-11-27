# Review Checklist

## Before Adding Structure

| Question | If "no," do not add it |
|----------|----------------------|
| Does this solve a problem that exists right now? | Speculative |
| Would removing this make the code worse in a concrete way? | Ornamental |
| Is this the simplest way to solve this problem? | Over-engineered |
| Can I name the specific files/features that benefit? | Vague |

## Before Extracting Shared Code

All three must be true:

1. The concept is stable (not still changing independently across features)
2. Ownership is clear
3. Extraction improves clarity (not just reduces line count)

Strong default: do not extract for only two uses. Two occurrences that look the same often diverge. Extract earlier only when the shared concept is clearly stable and extraction materially sharpens the code.

## Before Creating an Interface

Only two valid reasons:

1. 2+ real implementations exist right now
2. A genuine testing seam that cannot be solved by refactoring into smaller functions

"Future flexibility" and "clean architecture" are not valid reasons.

## Signs of Over-Abstraction

- `domain/`, `application/`, `infrastructure/` directories inside a feature
- An interface with exactly one implementation
- A wrapper around something already ergonomic
- An event bus connecting same-process features for "decoupling"
- A `BaseService` or `BaseRepository` abstract class
- Types in one place, logic in another, persistence in a third -- for the same feature
- More files in the feature than distinct concerns

## Signs of Under-Structure

- `service.ts` over ~800 lines with unrelated concerns
- Features importing another feature's `service.ts`, `persistence.ts`, or other internals instead of its `index.ts`
- Business logic in `lib/`
- One feature handling two independently-changing capabilities
- Types scattered across files instead of in `types.ts`

## Red Flags

| Flag | Drift direction |
|------|----------------|
| `repositories/` directory | Repository-interface pattern |
| `ports/` or `adapters/` | Hexagonal architecture |
| Event emitter between local features | Event-driven indirection |
| `shared/services/` | Horizontal service layer |
| Business rules in `lib/` | Feature boundary violation |
| `domain/` `application/` `infrastructure/` in a feature | Clean architecture layering |
| `I<Thing>` interface with one `<Thing>` implementation | Interface-per-class habit |
| "We might need to swap this out later" | Speculative abstraction |

## Split / Keep / Share

| Situation | Action |
|-----------|--------|
| service.ts > 800 lines, logic clusters into distinct concerns | Split into two features |
| service.ts > 800 lines, logic is cohesive | Keep |
| Same logic in 2 features | Usually keep duplicated -- two occurrences often diverge |
| Same logic in multiple features, concept is stable | Extract to `lib/` or shared feature |
| AI/agent concerns alongside core logic | Add `agents.ts`/`prompts.ts` to feature, do not split |
| Circular imports between features | Merge or extract shared concept |
| Need hard boundary enforcement | Promote to workspace package |
| "Feels like it should be a package" | Leave as folder |
