# Feature Shape

## Canonical Layout

```
src/features/<name>/
  types.ts        # Types, branded types, row types. No runtime code.
  persistence.ts  # Database queries. Concrete functions. No interfaces.
  service.ts      # Business logic. Internal to the feature.
  index.ts        # Public exports. Cross-feature import surface. Keep small.
```

Optional files -- add only when the concern is substantial enough to justify separation:

| File | When |
|------|------|
| `rules.ts` | Complex business rules worth isolating as pure functions |
| `validators.ts` | Branded type constructors, boundary validation functions |
| `parsing.ts` | Non-trivial input parsing/transformation |
| `prompts.ts` | AI/LLM prompt templates |
| `agents.ts` | AI agent definitions |

## types.ts

No runtime code. No external package imports (type-only imports are fine).

```typescript
type InvoiceId = string & { readonly __brand: 'InvoiceId' };
type CustomerId = string & { readonly __brand: 'CustomerId' };
type InvoiceStatus = 'draft' | 'sent' | 'paid' | 'overdue';

interface InvoiceLineItem {
  readonly description: string;
  readonly quantity: number;
  readonly unitPrice: number;
}

interface Invoice {
  readonly id: InvoiceId;
  readonly customerId: CustomerId;
  readonly status: InvoiceStatus;
  readonly lineItems: readonly InvoiceLineItem[];
  readonly issuedAt: Date;
  readonly dueAt: Date;
  readonly total: number;
}

// Row type mirrors database schema
interface InvoiceRow {
  id: string;
  customer_id: string;
  status: string;
  line_items: string;
  issued_at: Date;
  due_at: Date;
  total: string;
}
```

Use `interface` for object shapes, `type` for unions, branded types, and computed types. Brand any value with domain meaning beyond its primitive type.

## persistence.ts

Concrete query functions. Row conversion is internal (not exported). Type assertions `as BrandedType` are acceptable here -- trusted interior conversion from database.

```typescript
import type { Database } from '../../lib/db';
import type { Invoice, InvoiceId, InvoiceRow } from './types';

function toRow(invoice: Invoice): InvoiceRow { /* ... */ }
function fromRow(row: InvoiceRow): Invoice { /* ... */ }

export async function findById(
  db: Database, id: InvoiceId,
): Promise<Invoice | null> {
  const row = await db.selectFrom('invoices')
    .selectAll().where('id', '=', id).executeTakeFirst();
  return row ? fromRow(row) : null;
}

export async function insert(
  db: Database, invoice: Invoice,
): Promise<void> {
  await db.insertInto('invoices').values(toRow(invoice)).execute();
}
```

## service.ts

Business logic and orchestration. Imports own `persistence.ts` internally. Calls other features through their `index.ts`.

```typescript
import type { Database } from '../../lib/db';
import type { Invoice, InvoiceId } from './types';
import * as persistence from './persistence';

export async function getInvoice(
  db: Database, id: InvoiceId,
): Promise<Invoice | null> {
  return persistence.findById(db, id);
}

export async function markAsPaid(
  db: Database, id: InvoiceId,
): Promise<Invoice | null> {
  const invoice = await persistence.findById(db, id);
  if (!invoice) return null;
  if (invoice.status === 'paid') return invoice;
  await persistence.updateStatus(db, id, 'paid');
  return { ...invoice, status: 'paid' };
}
```

## index.ts

Selective re-exports. Not everything is public. The less you export, the freer you are to change internals.

```typescript
export type { Invoice, InvoiceId, InvoiceStatus } from './types';
export { getInvoice, markAsPaid } from './service';
```

## validators.ts (optional)

Branded type constructors. The only place `as BrandedType` is acceptable on untrusted data -- after validation.

```typescript
import type { InvoiceId } from './types';

export function validateInvoiceId(input: unknown): InvoiceId {
  if (typeof input !== 'string') throw new Error('Invoice ID must be a string');
  if (!input.startsWith('inv_')) throw new Error('Invoice ID must start with inv_');
  if (input.length !== 24) throw new Error('Invoice ID must be 24 characters');
  return input as InvoiceId;
}
```

## lib/ Discipline

`lib/` is for cross-cutting primitives only: `db.ts`, `ids.ts`, `dates.ts`, `logging.ts`, `env.ts`.

The test: would this code make sense in a completely different project with a different business domain? If not, it belongs in a feature.

Business logic, feature-specific types, single-feature helpers, and vague grab bags (`utils.ts`, `helpers.ts`, `common.ts`) do not belong in `lib/`.
