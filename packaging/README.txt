Allergen Check
==============

Paste an ingredient list into a web page and get a verdict on each ingredient
(FLAG / OK, the allergen terms it matched and why they are flagged), plus a summary.
Everything runs on your own computer; nothing is sent over the internet.

STARTING IT
-----------
Windows:  double-click allergen-check.exe. If SmartScreen says "Windows protected your PC",
          click "More info", then "Run anyway".
macOS:    the first time, right-click (or Control-click) allergen-check, choose Open, then
          Open again. macOS asks this because the program is not signed by Apple. After
          that, double-click it. If macOS still refuses, run this in Terminal in this folder:
              xattr -d com.apple.quarantine allergen-check
Linux:    run ./allergen-check from a terminal in this folder.

A window shows the program's status, and your browser opens at http://127.0.0.1:8765/
(if it doesn't, open that address yourself). Close the window, or press Ctrl+C in it, to stop.

OPTIONS (from a terminal)
-------------------------
  -p, --port <PORT>   Port to listen on (default 8765; 0 picks a free port)
  -d, --data <DIR>    Load the allergen list from another folder
      --no-browser    Don't open a browser window

ALLERGEN DATA
-------------
The allergen list is in the "data" folder next to the program, and is read each time it starts:

  data/terms.csv     columns: term, primary allergen
  data/primary.csv   columns: primary allergen, notes (why it is flagged)

Edit them in Excel, Numbers or a text editor and save as CSV. Every primary allergen named in
terms.csv must also appear in primary.csv. If the data folder is missing, the program uses
the list it was built with.

Ingredients are separated by semicolons or line breaks (not commas, because chemical names
contain them). A term matches when it appears in an ingredient as a whole word, ignoring case.
