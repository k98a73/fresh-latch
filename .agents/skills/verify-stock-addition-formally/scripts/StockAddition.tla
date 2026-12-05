---- MODULE StockAddition ----
EXTENDS Integers

CONSTANT CheckStockLimit
VARIABLES stock, outcome

MaxStock == 2147483647
Requests == {1, 2}
Quantity == 1

Init ==
    /\ stock \in {0, MaxStock - 2, MaxStock - 1}
    /\ outcome = [request \in Requests |-> "Pending"]

Result ==
    IF CheckStockLimit /\ stock > MaxStock - Quantity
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

Done ==
    /\ \A request \in Requests: outcome[request] # "Pending"
    /\ UNCHANGED <<stock, outcome>>

Next == AddStock \/ Done

NoDatabaseOverflow ==
    \A request \in Requests: outcome[request] # "DatabaseOverflow"
====
