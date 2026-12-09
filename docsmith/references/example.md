# Worked example

A tiny repo with `src/services/billing.ts`:

```ts
export class Invoice extends BaseDoc implements Payable {
  total(): number { /* sums the lines */ }
}
export function applyDiscount(invoice: Invoice, percent: number): number { /* ... */ }
```

```
$ docsmith status .
all new: no document written yet, 1 file(s) worth documenting

$ docsmith plan . --human
Plan 3f9c...: 1 file(s), 1 request(s), 1,480 input characters (characters and request count only; ...)

$ docsmith check draft.md --file src/services/billing.ts --write docs/billing.md
```

`draft.md`, written by the agent:

```
## Technical

`src/services/billing.ts` defines `Invoice`, which extends `BaseDoc` and implements `Payable`. `total()` sums
the invoice lines; `applyDiscount` takes a percentage off that total.

## Non-technical

An invoice adds up what a customer owes. A discount can be applied as a percentage of the total.
```

`docs/billing.md` now also holds the generated Structure section (`Invoice` extends `BaseDoc`, implements
`Payable`; function `applyDiscount`) and the source hash record. After someone edits `billing.ts`:

```
$ docsmith status .
1 of 1 documented file(s) changed since their document was written; 0 fresh, 0 missing, 0 not yet documented
Refresh (changed):
  src/services/billing.ts
```
