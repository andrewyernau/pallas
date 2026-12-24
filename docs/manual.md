# Pallas manual

## First steps

Pallas runs a chess tournament from the registration to the report for the federation. Everything is done from the menus at the top, and what cannot be done at that moment appears in gray.

A tournament always follows the same path. You create it, add the players, close the registration and start it. Then, for each round, you pair it, publish it, write down the results and close it. After the last round the final standings are ready.

There is no need to save. Every change is kept on your computer at once, and Pallas works without an internet connection. When you open the program you see the list of your tournaments. Double click on one to open it, and use "Close tournament" in the File menu to go back to the list.

The language can be changed in the View menu, between Español and English. The listings are exported in the language that you are using.

## Creating a tournament

Choose "New tournament..." in the File menu. Only the name is mandatory, because the rest already has usual values. You can change them later with "Tournament details..." while the registration is open, but not after the start.

The system decides who plays against whom. "FIDE Swiss (Dutch)" is the usual one for an open, "Round robin" makes everybody play against everybody once, and "Double round robin" twice. In a round robin the number of rounds depends on the players, so Pallas calculates it.

"Time control" decides which rating is used, the standard, the rapid or the blitz one. If a player has no rapid or blitz rating, the standard one is used.

"Byes per player" is how many half-point byes each player can ask for. "Baku acceleration" gives virtual points to the strongest half in the first rounds of a Swiss tournament, so that they meet each other sooner. It is useful when there are many players for few rounds.

The tie-breaks are applied in the order of the list. Select one to move it up or remove it, and add others with the list below. Those of Buchholz are not valid in a round robin.

Mark "FIDE rated" if the tournament is going to be rated. Then Pallas asks for the FIDE ID and the federation of every player before closing the registration.

## Adding players

Choose "Add player..." in the Players menu, or press the Insert key. Write the data and press Enter, and the form is ready for the next player. Only the last name is mandatory. A player without a rating leaves it empty.

While you type the last name, Pallas offers the players of your other tournaments and those of the FIDE list if you have imported it. Click on one instead of typing the data.

To correct a player, double click on the row. The rating and the title can only change while the registration is open, and the rest can be corrected at any moment. "Remove player..." is for somebody who was registered by mistake.

A player can also be added after the start of a Swiss tournament. The rounds already paired count as not played, and the numbers of the players are assigned again. A round robin does not accept late entries.

## The FIDE rating list

Download the combined list in text from ratings.fide.com/download_lists.phtml. The file is called players_list.zip and you do not have to extract it. Then choose "Import the FIDE rating list..." in the File menu.

FIDE publishes a new list every month. When you import it, the players that you had saved with their FIDE ID get their new data, also in the tournaments with the registration open. The tournaments that have already started keep the ratings that they had.

## Starting the tournament

"Close registration" checks that nothing is missing and gives each player a number, from the highest rating to the lowest. If you need to change something, "Reopen registration" goes back.

"Start tournament..." pairs the first round. In a Swiss tournament it asks which color number 1 has. It should be drawn by lots, and Pallas can do it for you with "Draw lots".

In a round robin it asks how to give the numbers, because they decide the whole calendar. The usual way is to draw them by lots, but they can also follow the rating.

## Pairing a round

"Pair the next round" makes the pairing and shows it. It is only a draft and nobody else should see it yet. If something is wrong you can go back with "Undo the pairing".

Before publishing a round of a Swiss tournament you can change it by hand. "Swap players..." puts each one in the place of the other, and "Swap the colors of the board" turns around the selected board. Pallas warns you if the change breaks a basic rule, such as playing twice against the same opponent. Change it only when you have a good reason, because the calculated pairing is the one that the rules ask for.

When it is right, choose "Publish the pairing...". From then on it cannot be undone. To print it, use "Export this list to PDF..." in the File menu.

Sometimes no pairing complies with the rules, which can happen with few players and many rounds. Pallas tells you, and offers to pair those who are next to each other in the standings for you to arrange them.

## Absences and withdrawals

Select the player in the list and use the Players menu. "Half-point bye in the next round" gives half a point to somebody who asked for it, and "Absent in the next round" gives none. "Plays the next round" cancels both. They have to be written before pairing the round.

"Withdraw from the tournament" is for somebody who is not going to play any more. If it was a mistake, or the player comes back, use "Return to the tournament".

In a round robin there are no byes. When somebody withdraws, the opponents win the remaining games without playing. If the player left before completing half of the games, the results stay in the crosstable but give no points to anybody.

## Results

Once the round is published, select a board and press 1 if White wins, 5 for a draw or 0 if Black wins. The selection goes to the next board, so you can write all the results without the mouse. The arrow keys move the selection.

When somebody does not show up, use the Round menu, which has an option for White, another for Black and another when nobody comes. Those games are not rated.

When all the results are in, choose "Close round". You can still correct a result later. Pallas asks for confirmation, and the correction changes the standings but not the rounds that are already paired.

## Standings and listings

The View menu has the list of players, the last round, the standings, the rating changes and, in a round robin, the crosstable. The Page Up and Page Down keys go from one round to another.

Two players share the same rank when they are still tied after all the tie-breaks. The rules of your tournament say what to do then.

The rating changes are an estimate of what FIDE will calculate for each player with the games of this tournament. FIDE rounds the sum of all the tournaments of the month.

"Export this list to PDF..." saves what is on the screen, ready to print. "Export everything to Excel..." saves all the listings in one workbook, with one sheet for each.

## The report for FIDE

Open "Details for the FIDE report..." in the Tournament menu and write the city, the federation of the tournament, the arbiters and the date of each round. Then choose "Export the tournament to TRF..." in the File menu. That is the file that the federations send to FIDE. If the tournament is marked as FIDE rated and something is missing, Pallas tells you what it is. You can complete it and export the file again.

The sex and the date of birth of the players are also part of the report. They can be completed after the start, and importing the FIDE list fills in the sex and the year of birth.

FIDE has not endorsed Pallas yet, so check with your federation before using it in a rated tournament.

## Other programs and backups

"Import a TRF tournament..." opens the file of a tournament made with another program. If it is not over, you can go on with it in Pallas. When the file has something that Pallas does not support, such as teams, it explains the reason and imports nothing.

All your tournaments and players are in a single file called pallas.db. On Windows it is in %APPDATA%\Pallas\data, on Linux in ~/.local/share/pallas and on macOS in ~/Library/Application Support/Pallas. Close the program and copy that file to make a backup.
