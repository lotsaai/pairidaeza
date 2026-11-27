# Examples

## Good: A Vertical Feature

```
src/features/transaction-labeling/
  types.ts
  persistence.ts
  service.ts
  agents.ts       # AI agent -- this feature uses LLMs
  prompts.ts      # prompt templates for the agents
  index.ts
```

Everything the feature needs is here. Delete this folder and the capability is cleanly removed.

## Bad: The Same Feature as Layered Architecture

```
src/
  domain/
    entities/Transaction.ts
    value-objects/TransactionLabel.ts
    repositories/ITransactionLabelRepository.ts
    events/TransactionLabeled.ts
  application/
    use-cases/LabelTransactionUseCase.ts
    dto/LabelTransactionDto.ts
  infrastructure/
    repositories/TransactionLabelRepository.ts
    ai/TransactionLabelingAgent.ts
  presentation/
    controllers/TransactionLabelController.ts
```

Same feature, 10 files across 4 directories. Deleting the capability requires hunting through every layer. The interface `ITransactionLabelRepository` has one implementation. The event `TransactionLabeled` is consumed by nothing. The use-case class wraps one function call. Every layer boundary is pure ceremony.

## Bad: Over-Abstracted Persistence

```typescript
// types.ts
interface TransactionRepository {
  findById(id: TransactionId): Promise<Transaction | null>;
  save(tx: Transaction): Promise<void>;
  findByWallet(walletId: WalletId): Promise<Transaction[]>;
}

// repository.ts
class SqlTransactionRepository implements TransactionRepository {
  constructor(private db: Database) {}

  async findById(id: TransactionId): Promise<Transaction | null> {
    const row = await this.db.selectFrom('transactions')
      .selectAll().where('id', '=', id).executeTakeFirst();
    return row ? fromRow(row) : null;
  }
  // ... identical pattern for every method
}
```

The interface has one implementation. The class adds constructor ceremony for no benefit. This should be:

```typescript
// persistence.ts
export async function findById(
  db: Database,
  id: TransactionId,
): Promise<Transaction | null> {
  const row = await db.selectFrom('transactions')
    .selectAll().where('id', '=', id).executeTakeFirst();
  return row ? fromRow(row) : null;
}
```

Same result. No interface. No class. No constructor. The `db` parameter is explicit.

## Bad: Event Bus for Local Communication

```typescript
// transaction-labeling/service.ts
import { eventBus } from '../../lib/events';

export async function labelTransaction(db, txId) {
  const label = await computeLabel(db, txId);
  await persistence.saveLabel(db, txId, label);
  eventBus.emit('transaction:labeled', { txId, label }); // why?
}

// portfolio/service.ts
import { eventBus } from '../../lib/events';

eventBus.on('transaction:labeled', async ({ txId, label }) => {
  await recalculatePortfolio(db, txId);
});
```

These are two features in the same process. The event bus adds indirection, makes the call graph invisible, and introduces error handling complexity (what happens when the listener throws?). This should be:

```typescript
// transaction-labeling/service.ts
import { recalculatePortfolio } from '../portfolio';

export async function labelTransaction(db, txId) {
  const label = await computeLabel(db, txId);
  await persistence.saveLabel(db, txId, label);
  await recalculatePortfolio(db, txId); // direct call through index.ts
}
```

## Bad: lib/ as Junk Drawer

```
src/lib/
  db.ts              # fine -- cross-cutting primitive
  logging.ts         # fine -- cross-cutting primitive
  ids.ts             # fine -- cross-cutting primitive
  transactionUtils.ts   # BAD -- business logic
  portfolioHelpers.ts   # BAD -- business logic
  formatters.ts         # BAD -- used by one feature
  constants.ts          # BAD -- grab bag
  validators.ts         # BAD -- mix of feature-specific validation
```

`transactionUtils.ts` and `portfolioHelpers.ts` are feature logic hiding in `lib/`. Move them to their features. `formatters.ts` is used by one feature -- move it there. `constants.ts` and `validators.ts` are grab bags -- break them up by feature.

## Good: Justified Feature Package

A feature handling PDF generation pulls in a heavy native dependency. Making it a workspace package means other features don't transitively depend on it, and the build can cache it independently.

```
packages/invoice-pdf/
  package.json      # declares heavy dependency
  src/
    types.ts
    persistence.ts
    service.ts
    index.ts
```

The trigger was concrete: dependency isolation and build caching. Not "it felt like it should be a package."

## Good: Feature With Complex Rules Separated

```
src/features/tax-lot-matching/
  types.ts
  persistence.ts
  rules.ts          # FIFO, LIFO, specific-ID matching algorithms
  service.ts        # orchestrates: load lots, apply rules, persist result
  index.ts
```

`rules.ts` exists because the matching algorithms are ~200 lines of pure logic that benefit from isolation. `service.ts` orchestrates. Neither file is trivial enough to fold into the other.

## Bad: Premature Feature Split

```
src/features/
  invoice-creation/
    types.ts
    persistence.ts
    service.ts
    index.ts
  invoice-sending/
    types.ts          # imports half its types from invoice-creation
    persistence.ts    # queries the same tables as invoice-creation
    service.ts
    index.ts
```

These share most of their types and hit the same database tables. They are one feature split prematurely. The result is two half-features that constantly import from each other. Merge them.
