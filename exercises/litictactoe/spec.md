# litictactoe exercise spec

## Purpose

This spec is the fixed test the motor uses to evaluate the seed. Each round starts from an empty repository that receives the seed and this text, unchanged.

Between rounds, only the motor and seed versions change. The spec changes only by human decision and gets a new version number. Rounds run against different spec versions are not compared.

Spec version: 0.1 (draft).

## Product vision

litictactoe is a tic-tac-toe site inspired by lichess.org: free, ad-free, fast and open. People can play against the computer or against another person online. The project is a parody: it takes a trivial game far too seriously, with ratings, eight computer levels and move-by-move analysis. The exaggeration is intentional.

Audience: anyone with a browser, including old browsers, slow connections and browsers with JavaScript turned off.

The site goes live with real users. Effectiveness is measured by:

- games completed per day;
- share of games abandoned because of an error or a freeze;
- share of games played without JavaScript that reach the end.

## Principles

The site follows resilient web design: each layer works on its own, and the next one only improves the experience.

1. **HTML**: every essential feature works with forms and links, with the server returning full pages.
2. **CSS**: makes the board look good and readable, but the page stays playable without CSS.
3. **JavaScript**: makes moves instant and online games real-time. If the script fails or doesn't load, the site falls back to the HTML layer without losing the game.

Rules for the whole product:

- the server is the authority: it validates every move and never trusts the browser;
- every game has its own URL that shows the current state and can be shared;
- the browser's back button works the way people expect;
- the site is written in English and ready for translation, like lichess: no interface text is hard-coded, and a new language needs only a translation file.

## Functional requirements

The requirements are split into six milestones, in order. A milestone starts only after the previous one passes all its acceptance criteria. Milestones 1 and 2 are easy on purpose; the work that really tests the harness starts at milestone 3.

1. **Against the computer, without JavaScript**
    - The board is a form: each empty square is a button, each move is a POST.
    - The server validates the move, plays the computer's reply and returns the page with the new board.
    - Difficulty levels without AI: the game is solved, so the computer looks up a table of every position (5,478 legal positions, 765 after merging rotations and reflections) and the optimal move for each. There are eight levels, 1 to 8, like on lichess. Level 8 always plays the optimal move and never loses; lower levels replace the optimal move with a random one at a fixed probability, higher the lower the level.
    - The player chooses to play as X or O.
    - Detects wins and draws and offers a new game.
2. **JavaScript layer**
    - Moves without reloading the page, keeping the same URL and the browser history.
    - Game page with the move list and move-by-move navigation.
3. **Two people online**
    - Creating a challenge generates a link; whoever opens it joins the game.
    - Without JavaScript: the game updates when the page is reloaded.
    - With JavaScript: real-time updates.
    - Resign and offer a draw.
4. **Accounts and rating**
    - Sign-up with username and password, no email required.
    - Playing without an account remains possible.
    - Glicko-2 rating, computed only for games between two accounts.
    - Public profile with rating and game history.
5. **Lobby and clock**
    - List of open challenges and quick pairing by rating.
    - Time controls with a clock per player, enforced by the server.
    - Watching a game in progress.
6. **Export**
    - Export a game as text, using a simple square notation (a1 to c3).
    - Import that text and replay the game.

## Non-functional requirements

| Area | Requirement |
| --- | --- |
| No JavaScript | Milestones 1, 3 and 4 playable from start to finish with JavaScript turned off |
| Weight | Game page at most 30 KB transferred (compressed, fonts excluded) |
| Speed | Server response to a move within 200 ms at p95 |
| Accessibility | WCAG 2.2 level AA; the whole game playable by keyboard and screen reader |
| HTML | Pages valid in the W3C validator |
| Security | Server validates every move; passwords hashed with Argon2; CSRF protection on forms |
| Stack and deploy | Product written in Rust. One container, started with one command documented in the repository |
| Browsers | Works on the last two versions of the major browsers; without JavaScript, on any browser that submits forms |

## Out of scope

Not part of this spec version: native mobile apps, chat between players, tournaments, game variants (4x4, ultimate tic-tac-toe), social login, sending email, ads and any kind of payment.

## Acceptance criteria

A milestone passes when all its criteria pass in an automated test. These acceptance tests are stored with this spec, in the motor's repository, and a round cannot change them.

| Milestone | Verifiable criterion |
| --- | --- |
| 1 | With JavaScript off, a full game against each level ends in a correct win, loss or draw |
| 1 | The table covers all 5,478 legal positions, and level 8 loses none of the 255,168 possible games |
| 1 | An invalid or out-of-turn move sent by POST is rejected by the server |
| 2 | With JavaScript on, a move doesn't reload the page and the back button steps back move by move |
| 2 | If the script is blocked mid-game, the game continues through the HTML layer |
| 3 | Two sessions play a game through the challenge link, with and without JavaScript |
| 3 | With JavaScript, a move reaches the opponent within 1 second |
| 4 | Rating changes only in games between accounts and follows Glicko-2 on the test cases |
| 5 | A player who runs out of time loses, even if the browser tries to send the move afterwards |
| 6 | Exporting and importing a game reproduces the same moves |
| All | Non-functional requirements pass the automated checks (weight, validator, accessibility) |

## Round rules

A round starts with an empty repository, the seed planted by the motor and this spec. It ends when all milestones pass or when the budget runs out.

- The cost cap is 50 US dollars per round, the same for every round of the same spec version. When the cap is reached, the round stops.
- The human steps in only when the harness asks for a decision or when the manual brake is pulled. Each intervention is logged with start, end and reason.
- The harness does not read previous rounds. Each round starts from zero.

What each round measures:

| Metric | Type |
| --- | --- |
| Hours of human supervision | Primary |
| Total cost in money | Efficiency |
| Wall-clock time to each milestone | Efficiency |
| Milestones completed | Efficacy |
| PRs opened, merged and reverted | Efficacy |
| Bugs found after a milestone passed | Efficacy |
