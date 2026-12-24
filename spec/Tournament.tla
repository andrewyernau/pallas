----------------------------- MODULE Tournament -----------------------------
(* The life of a Swiss tournament in Pallas, from the draft to the archive.  *)
(*                                                                           *)
(* It says what the arbiter can do at each moment. How the players are       *)
(* paired is left open, any pairing without repeated opponents is good here, *)
(* because the Dutch system is checked against bbpPairings.                  *)
(*                                                                           *)
(* tests/tournament_specification.rs compares the Rust code with this file.  *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    NumberOfPlayers,
    NumberOfRounds,
    PlayersWithRequests,    \* who can ask for a bye, to keep the model small
    MaxHalfPointByes        \* how many each player can ask for

Players == 1..NumberOfPlayers
Rounds == 1..NumberOfRounds

VARIABLES
    status,         \* of the tournament
    participants,   \* what each player is doing in the tournament
    requests,       \* the byes requested for each round
    rounds,         \* the status of each round
    opponents,      \* the opponent of each player in each round, or 0
    byes,           \* the bye of each player in each round
    changed,        \* if the arbiter changed the pairing of each round by hand
    results         \* the result of each player in each round

vars == <<status, participants, requests, rounds, opponents, byes, changed, results>>

setup == <<requests, rounds, opponents, byes, changed, results>>
games == <<opponents, byes, changed>>

-----------------------------------------------------------------------------

Registered == {p \in Players : participants[p] # "None"}
PairedRounds == {r \in Rounds : rounds[r] # "None"}
LastRound == Cardinality(PairedRounds)
NextRound == LastRound + 1

HaveMet(p, q) == \E r \in Rounds : opponents[r][p] = q
HadAllocatedBye(p) == \E r \in Rounds : byes[r][p] = "Allocated"

Init ==
    /\ status = "Draft"
    /\ participants = [p \in Players |-> "None"]
    /\ requests = [r \in Rounds |-> [p \in Players |-> "None"]]
    /\ rounds = [r \in Rounds |-> "None"]
    /\ opponents = [r \in Rounds |-> [p \in Players |-> 0]]
    /\ byes = [r \in Rounds |-> [p \in Players |-> "None"]]
    /\ changed = [r \in Rounds |-> FALSE]
    /\ results = [r \in Rounds |-> [p \in Players |-> "None"]]

-----------------------------------------------------------------------------
(* The tournament *)

Register(p) ==
    /\ status \in {"Draft", "InProgress"}
    /\ participants[p] = "None"
    /\ participants' = [participants EXCEPT ![p] = "Active"]
    /\ UNCHANGED <<status, setup>>

Unregister(p) ==
    /\ status = "Draft"
    /\ participants[p] # "None"
    /\ participants' = [participants EXCEPT ![p] = "None"]
    /\ requests' = [r \in Rounds |-> [requests[r] EXCEPT ![p] = "None"]]
    /\ UNCHANGED <<status, rounds, games, results>>

\* With N players nobody can play more than N - 1 rounds without repeating
MarkReady ==
    /\ status = "Draft"
    /\ Cardinality(Registered) >= 2
    /\ Cardinality(Registered) > NumberOfRounds
    /\ status' = "Ready"
    /\ UNCHANGED <<participants, setup>>

BackToDraft ==
    /\ status = "Ready"
    /\ status' = "Draft"
    /\ UNCHANGED <<participants, setup>>

Start ==
    /\ status = "Ready"
    /\ status' = "InProgress"
    /\ UNCHANGED <<participants, setup>>

Archive ==
    /\ status = "Finished"
    /\ status' = "Archived"
    /\ UNCHANGED <<participants, setup>>

-----------------------------------------------------------------------------
(* The participants *)

\* Withdrawn or disqualified, it is the same for the pairings
Leave(p) ==
    /\ status = "InProgress"
    /\ participants[p] = "Active"
    /\ participants' = [participants EXCEPT ![p] = "Left"]
    /\ UNCHANGED <<status, setup>>

Reinstate(p) ==
    /\ status = "InProgress"
    /\ participants[p] = "Left"
    /\ participants' = [participants EXCEPT ![p] = "Active"]
    /\ UNCHANGED <<status, setup>>

RequestBye(p, r, kind) ==
    /\ status \in {"Draft", "Ready", "InProgress"}
    /\ p \in Registered
    /\ r > LastRound
    /\ kind = "Half" =>
        Cardinality({s \in Rounds \ {r} : requests[s][p] = "Half"}) < MaxHalfPointByes
    /\ requests' = [requests EXCEPT ![r][p] = kind]
    /\ UNCHANGED <<status, participants, rounds, games, results>>

CancelBye(p, r) ==
    /\ r > LastRound
    /\ requests[r][p] # "None"
    /\ requests' = [requests EXCEPT ![r][p] = "None"]
    /\ UNCHANGED <<status, participants, rounds, games, results>>

-----------------------------------------------------------------------------
(* The rounds *)

Available(r) == {p \in Registered : participants[p] = "Active" /\ requests[r][p] = "None"}

\* The opponent of each player in every pairing, respecting the rules or not. The
\* one who gets the pairing-allocated bye is alone and has 0, like those who do
\* not play.
Pairings(r) ==
    {pairing \in [Players -> Players \cup {0}] :
        LET alone == {p \in Available(r) : pairing[p] = 0} IN
        /\ \A p \in Players \ Available(r) : pairing[p] = 0
        /\ \A p \in Available(r) \ alone :
            /\ pairing[p] # p
            /\ pairing[p] \in Available(r)
            /\ pairing[pairing[p]] = p
        /\ Cardinality(alone) = Cardinality(Available(r)) % 2}

LegalPairings(r) ==
    {pairing \in Pairings(r) :
        \A p \in Available(r) :
            IF pairing[p] = 0 THEN ~HadAllocatedBye(p) ELSE ~HaveMet(p, pairing[p])}

ByeOf(p, r, opponent) ==
    CASE p \notin Registered -> "None"
      [] participants[p] = "Left" -> "Zero"
      [] requests[r][p] # "None" -> requests[r][p]
      [] opponent = 0 -> "Allocated"
      [] OTHER -> "None"

AddRound(pairings, byHand) ==
    /\ status = "InProgress"
    /\ NextRound \in Rounds
    /\ LastRound > 0 => rounds[LastRound] = "Completed"
    /\ Available(NextRound) # {}
    /\ \E pairing \in pairings :
        /\ opponents' = [opponents EXCEPT ![NextRound] = pairing]
        /\ byes' = [byes EXCEPT ![NextRound] =
                [p \in Players |-> ByeOf(p, NextRound, pairing[p])]]
    /\ rounds' = [rounds EXCEPT ![NextRound] = "Paired"]
    /\ changed' = [changed EXCEPT ![NextRound] = byHand]
    /\ UNCHANGED <<status, participants, requests, results>>

Pair == NextRound \in Rounds /\ AddRound(LegalPairings(NextRound), FALSE)

\* The rules may leave no legal pairing, and then the arbiter decides
PairByHand == NextRound \in Rounds /\ AddRound(Pairings(NextRound), TRUE)

HasDraft ==
    /\ status = "InProgress"
    /\ LastRound > 0
    /\ rounds[LastRound] = "Paired"

HasPlace(p) == opponents[LastRound][p] # 0 \/ byes[LastRound][p] = "Allocated"

\* Each one takes the place of the other
SwapPlayers(p, q) ==
    /\ HasDraft
    /\ HasPlace(p) /\ HasPlace(q)
    /\ LET Other(x) == CASE x = p -> q [] x = q -> p [] OTHER -> x IN
        /\ opponents' = [opponents EXCEPT ![LastRound] =
                [x \in Players |-> Other(opponents[LastRound][Other(x)])]]
        /\ byes' = [byes EXCEPT ![LastRound] =
                [x \in Players |-> byes[LastRound][Other(x)]]]
    /\ changed' = [changed EXCEPT ![LastRound] = TRUE]
    /\ UNCHANGED <<status, participants, requests, rounds, results>>

\* On the board of that player. The colors are not in this specification
SwapColors(p) ==
    /\ HasDraft
    /\ opponents[LastRound][p] # 0
    /\ changed' = [changed EXCEPT ![LastRound] = TRUE]
    /\ UNCHANGED <<status, participants, requests, rounds, opponents, byes, results>>

Discard ==
    /\ HasDraft
    /\ rounds' = [rounds EXCEPT ![LastRound] = "None"]
    /\ opponents' = [opponents EXCEPT ![LastRound] = [p \in Players |-> 0]]
    /\ byes' = [byes EXCEPT ![LastRound] = [p \in Players |-> "None"]]
    /\ changed' = [changed EXCEPT ![LastRound] = FALSE]
    /\ UNCHANGED <<status, participants, requests, results>>

Publish ==
    /\ HasDraft
    /\ rounds' = [rounds EXCEPT ![LastRound] = "Published"]
    /\ UNCHANGED <<status, participants, requests, games, results>>

\* A result can be corrected later, even after the last round
SetResult(r, winner) ==
    /\ status \in {"InProgress", "Finished"}
    /\ rounds[r] \in {"Published", "InProgress", "Completed"}
    /\ opponents[r][winner] # 0
    /\ results' = [results EXCEPT ![r][winner] = "Win", ![r][opponents[r][winner]] = "Loss"]
    /\ rounds' = [rounds EXCEPT ![r] = IF @ = "Published" THEN "InProgress" ELSE @]
    /\ UNCHANGED <<status, participants, requests, games>>

Complete ==
    /\ status = "InProgress"
    /\ LastRound > 0
    /\ rounds[LastRound] \in {"Published", "InProgress"}
    /\ \A p \in Players : opponents[LastRound][p] # 0 => results[LastRound][p] # "None"
    /\ rounds' = [rounds EXCEPT ![LastRound] = "Completed"]
    /\ status' = IF LastRound = NumberOfRounds THEN "Finished" ELSE status
    /\ UNCHANGED <<participants, requests, games, results>>

-----------------------------------------------------------------------------

Next ==
    \/ \E p \in Players : Register(p)
    \/ \E p \in Players : Unregister(p)
    \/ MarkReady
    \/ BackToDraft
    \/ Start
    \/ Archive
    \/ \E p \in Players : Leave(p)
    \/ \E p \in Players : Reinstate(p)
    \/ \E p \in PlayersWithRequests, r \in Rounds, kind \in {"Half", "Zero"} :
        RequestBye(p, r, kind)
    \/ \E p \in PlayersWithRequests, r \in Rounds : CancelBye(p, r)
    \/ Pair
    \/ PairByHand
    \/ \E p \in Players : \E q \in (p + 1)..NumberOfPlayers : SwapPlayers(p, q)
    \/ \E p \in Players : SwapColors(p)
    \/ Discard
    \/ Publish
    \/ \E r \in Rounds, p \in Players : SetResult(r, p)
    \/ Complete

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* What must be true at every moment *)

TypeOK ==
    /\ status \in {"Draft", "Ready", "InProgress", "Finished", "Archived"}
    /\ participants \in [Players -> {"None", "Active", "Left"}]
    /\ requests \in [Rounds -> [Players -> {"None", "Half", "Zero"}]]
    /\ rounds \in [Rounds -> {"None", "Paired", "Published", "InProgress", "Completed"}]
    /\ opponents \in [Rounds -> [Players -> Players \cup {0}]]
    /\ byes \in [Rounds -> [Players -> {"None", "Allocated", "Half", "Zero"}]]
    /\ changed \in [Rounds -> BOOLEAN]
    /\ results \in [Rounds -> [Players -> {"None", "Win", "Loss"}]]

\* C.04.1, two participants do not play against each other more than once, unless
\* the arbiter decides it
NobodyMeetsTwice ==
    \A r, s \in Rounds, p \in Players :
        r < s /\ ~changed[s] /\ opponents[s][p] # 0 => opponents[r][p] # opponents[s][p]

\* C.04.1, nobody gets the pairing-allocated bye twice, with the same exception
OneAllocatedBye ==
    \A r, s \in Rounds, p \in Players :
        r < s /\ ~changed[s] /\ byes[s][p] = "Allocated" => byes[r][p] # "Allocated"

\* The two players of a board agree, and nobody plays and has a bye at once
RoundsAreConsistent ==
    \A r \in Rounds, p \in Players :
        /\ opponents[r][p] # 0 =>
            /\ opponents[r][opponents[r][p]] = p
            /\ byes[r][p] = "None"
        /\ (results[r][p] = "Win") = (opponents[r][p] # 0 /\ results[r][opponents[r][p]] = "Loss")

\* A round only starts when the previous one is over
OnlyTheLastRoundIsOpen ==
    \A r \in Rounds : r < LastRound => rounds[r] = "Completed"

NoResultsBeforePublishing ==
    \A r \in Rounds, p \in Players :
        rounds[r] \in {"None", "Paired", "Published"} => results[r][p] = "None"

\* The tournament is over exactly when all the rounds are, with every result
FinishedMeansComplete ==
    /\ (status \in {"Finished", "Archived"}) = (\A r \in Rounds : rounds[r] = "Completed")
    /\ \A r \in Rounds, p \in Players :
        rounds[r] = "Completed" /\ opponents[r][p] # 0 => results[r][p] # "None"

HalfPointByesAreLimited ==
    \A p \in Players :
        Cardinality({r \in Rounds : requests[r][p] = "Half"}) <= MaxHalfPointByes

-----------------------------------------------------------------------------
(* What no step can do *)

\* C.04.2, a published pairing does not change
PublishedPairingsAreFinal ==
    [][\A r \in Rounds :
        rounds[r] \notin {"None", "Paired"} =>
            /\ opponents'[r] = opponents[r]
            /\ byes'[r] = byes[r]
            /\ changed'[r] = changed[r]]_vars

CompletedRoundsStayCompleted ==
    [][\A r \in Rounds : rounds[r] = "Completed" => rounds'[r] = "Completed"]_vars

ResultsAreNeverLost ==
    [][\A r \in Rounds, p \in Players : results[r][p] # "None" => results'[r][p] # "None"]_vars

ArchivedIsForever == [][status # "Archived"]_vars

\* The arbiter always has something to do until the tournament is in the archive
NeverStuck == status # "Archived" => ENABLED Next

=============================================================================
