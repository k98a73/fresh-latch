# fresh-latch feature map

Run each journey on a newly migrated database using [verify-fresh-latch](../SKILL.md).

- [Public catalog](public-catalog.md) covers buyer-visible products and quantities.
- [Admin products](admin-products.md) covers registration, validation, and listing.
- [Stock addition](stock-addition.md) covers adding units and rejecting invalid additions.
- [Admin access](admin-access.md) covers the API key on each admin endpoint.
- [Checkout](checkout.md) covers holding Stock as a pending Order, including the concurrent-purchase no-overselling invariant.
- [Order lookup](order-lookup.md) covers looking up an Order by id and checkout email.
- [Payment](payment.md) covers recording a mock payment outcome and releasing held Stock on failure.

Expired holds can be released in two ways: the `orders:release-expired-holds` console command, or `POST /internal/expired-holds/release` with the `X-Scheduler-Key` header (401 without the key, 200 with it). The internal route is not yet a journey file; the checkout and payment journeys do not exercise expiry yet.
