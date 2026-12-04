# fresh-latch

A food online-sales API that sells limited stock first-come-first-served, built to prove that inventory never oversells under concurrent purchases.

## Language

### Catalog

**Product**:
A food item offered for first-come-first-served sale. Carries a **Per-order Limit** and has no sale window — it is either on sale or not.
_Avoid_: Item, Goods, SKU

**Stock**:
The sellable quantity of a **Product**. A **Hold** deducts it directly and a **Release** restores it, so it always equals what buyers can still purchase.
_Avoid_: inventory level, available quantity (as a separate concept)

**Per-order Limit**:
The maximum quantity of a **Product** allowed in a single **Order**, set per **Product**.
_Avoid_: purchase cap, quantity cap

### Ordering

**Guest Buyer**:
A purchaser identified by an email address only, with no account or authentication.
_Avoid_: Customer, User, account

**Order**:
A purchase request from a **Guest Buyer** containing one or more **Order Items**. Exactly one of: pending (holding stock, awaiting payment), confirmed (payment succeeded), failed (payment failed), expired (**Hold** timed out unpaid).
_Avoid_: Purchase, Cart, Transaction

**Order Item**:
One line of an **Order**: a single **Product**, a quantity within its **Per-order Limit**, and the unit price captured when the **Order** was placed.
_Avoid_: line item, order line

**Hold**:
The reservation of **Stock** created when an **Order** becomes pending. It lasts 15 minutes; all **Order Items** of an **Order** are held together or not at all.
_Avoid_: reservation, lock

**Release**:
Returning held **Stock** when an **Order** fails payment or its **Hold** expires.
_Avoid_: cancellation, rollback, unlock

### Payment

**Mock Payment**:
A payment attempt on a pending **Order** whose success or failure is declared explicitly by the caller; no real money moves.
_Avoid_: charge, real payment
