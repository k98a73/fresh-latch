---- MODULE StockAddition ----
EXTENDS Integers

CONSTANT CheckStockLimit
VARIABLES stock, held, outcome

MaxStock == 2147483647
Requests == {1, 2}
Quantity == 1

Init ==
    /\ stock \in {0, MaxStock - 2, MaxStock - 1}
    /\ held = 0
    /\ outcome = [request \in Requests |-> "Pending"]

Result ==
    IF CheckStockLimit /\ stock > MaxStock - Quantity - held
    THEN "Conflict"
    ELSE IF stock > MaxStock - Quantity
         THEN "DatabaseOverflow"
         ELSE "Added"

AddStock ==
    \E request \in Requests:
        /\ outcome[request] = "Pending"
        /\ LET result == Result IN
            /\ outcome' = [outcome EXCEPT ![request] = result]
            /\ stock' = IF result = "Added" THEN stock + Quantity ELSE stock
    /\ UNCHANGED held

Checkout ==
    /\ held = 0
    /\ stock >= Quantity
    /\ stock' = stock - Quantity
    /\ held' = Quantity
    /\ UNCHANGED outcome

Release ==
    /\ held = Quantity
    /\ stock' = stock + held
    /\ held' = 0
    /\ UNCHANGED outcome

Done ==
    /\ \A request \in Requests: outcome[request] # "Pending"
    /\ UNCHANGED <<stock, held, outcome>>

Next == AddStock \/ Checkout \/ Release \/ Done

NoDatabaseOverflow ==
    \A request \in Requests: outcome[request] # "DatabaseOverflow"

ReleaseFits == held <= MaxStock - stock
====
