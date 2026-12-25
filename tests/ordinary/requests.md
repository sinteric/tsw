# Ordinary programs

Each heading names a program in this directory, and the text under it is the
request it was written from. An AI that knew the names of a few tsw decisions
but not its rules wrote each program from its request and the paragraph quoted
here, and the programs stay as they were written, so the share that compiles
shows how much ordinary TypeScript tsw takes: "Write one TypeScript module
that passes `tsc --strict`. Use only the language and its standard library: no
imports, no DOM, no Node. Where the request names a host function, declare it
with `declare function`. Export the functions the request asks for. Write it
the way you normally would, with no comments."

## invoice-total

Total an invoice. A line has a description, a quantity, a unit price and an optional discount in percent. Return the subtotal, the tax at a given rate and the total, each rounded to two digits, and a text with the total formatted as `1,234.50`.

## task-board

A task has an id, a title, a status (todo, doing, done), an optional assignee and a priority from 1 to 3. Move a task to another status, count the tasks in each status, and list one person's open tasks with the highest priority first.

## mail-filter

Filter a list of mails by a search text such as `from:kim is:unread invoice`. Support `from:`, `to:`, `is:unread`, `is:starred` and plain words that must be in the subject or the body, ignoring case.

## csv-import

Parse CSV text with a header row into records, with quoted fields that may hold commas, quotes and line breaks. Report the line number of each row whose number of fields is wrong instead of failing.

## percent-done

Given projects with their tasks, each done or not, return for each project its name, how many tasks are done, how many there are and the percentage done with one digit, and `-` for a project with no tasks.

## undo-stack

An editor's history: apply an edit that replaces a range of the text, undo and redo. A new edit after an undo drops the redo list. Keep at most 100 steps.

## meeting-slots

Given busy times as start and end minutes of a day, find the free slots of at least a given length between working hours. Busy times may overlap and come in any order.

## contact-merge

Merge duplicate contacts: two contacts are the same person when they share an email, ignoring case. Keep the longest name, every email and every phone number once, and the most recent note.

## price-table

A price depends on the quantity, by tiers such as 1 to 9, 10 to 99 and 100 or more. Find the unit price for a quantity, the total for an order of several products, and say how many more units would reach the next cheaper tier.

## markdown-lite

Turn a small Markdown text into blocks: headings of level 1 to 3, bullet lists, numbered lists, code blocks and paragraphs. Inside a paragraph mark bold and inline code as spans.

## approval-flow

A request for approval goes through steps in order, each with a person who decides. Approve or reject the current step, refuse a decision by anyone else with a clear message, and say who the request waits for.

## chart-scale

For a line chart, pick round tick values that cover the data, map values to pixels for a given height and build the path text `M x y L x y`. Points may be missing, which starts a new line.

## inbox-screen

The state of an inbox screen: the mails, the selected id, the open folder and a search text. Handle the actions select, archive, star, search and open folder, each giving a new state, and choose the next mail when the selected one is archived.

## save-draft

Save a mail draft. The host functions are `saveDraft(id: string, body: string): Promise<{ ok: boolean; reason?: string }>` and `notify(text: string): void`. Trim the text, do nothing when it is empty, retry once when it fails, and tell the user the reason when it fails again.

## load-dashboard

Load a dashboard from three host functions, `loadOrders()`, `loadCustomers()` and `loadTargets()`, each async and each returning a list you define. Load them together, then return this month's revenue, the number of new customers and how far the target is reached. A failed load shows as a missing number, not as a failure of the page.

## form-check

Check a sign-up form with name, email, age and an optional website. Return the messages by field, and whether the form can be sent.

## tree-view

A folder tree: folders hold folders and files. List the visible rows with their depth given the set of open folders, find a file by its path, and total the size of a folder.

## tag-cloud

Count the tags over many notes, ignoring case but showing the spelling used most, and return the ten most used with a weight from 1 to 5.

## cart

A shopping cart as a class: add a product, change its quantity, remove it when the quantity is 0, apply a coupon that is either a percentage or an amount, and give the total, never below 0.

## due-dates

Given tasks with an optional due date as `YYYY-MM-DD` and today's date, group them into overdue, today, this week, later and no date, and say in words how late or soon each one is.

## repeat-event

A calendar event repeats every day, every week on given weekdays or every month on its day. List its dates between two dates. The 31st falls on the last day of a shorter month.

## chat-group

Group chat messages for display: messages of one author within five minutes go together, a new day starts with a separator, and unread messages start with a marker.

## table-formula

Work out the value of cells in a small spreadsheet. A cell holds a number, a text or a formula such as `=A1+B2*3` with parentheses. Report a cycle and a missing cell as errors in the cell.

## permission-check

People have roles, and roles allow actions on kinds of things, with `*` for all. Decide whether a person may do an action, and explain which role allowed it or that none did.

## stock-count

Apply stock movements, in, out and moved between places, to the starting stock. Return the stock by product and place, and refuse a movement that would make a stock negative, with the reason.

## text-diff

Compare two texts line by line and return which lines are kept, added or removed, using the longest common subsequence.

## queue-retry

A queue of jobs that call the host function `run(job: string): Promise<boolean>`. Run them one after another, retry a failed job up to three times, and return which jobs succeeded and which did not.

## color-tools

Parse a color as `#rgb` or `#rrggbb`, lighten or darken it by a percentage, mix two colors and choose black or white text by the contrast.

## survey-stats

For survey answers from 1 to 5, return the count of each answer, the mean, the median and the standard deviation, for all answers and for each department.

## route-match

Match a path such as `/projects/12/tasks/7` against patterns such as `/projects/:project/tasks/:task` and return the pattern's name and its parameters, or nothing.

## leave-balance

An employee earns 1.25 days of leave a month and takes leave in whole or half days. From the start month and the days taken, work out the balance after each month and refuse a request that would go below zero.

## json-settings

Read settings from a JSON text with a theme, a font size and a list of pinned items. Use a default for each part that is missing or wrong, and say which ones were replaced. Write the settings back as JSON.

## rate-limit

Allow at most N actions in any window of a given number of milliseconds for each person. Given the time of an action, say whether it is allowed and when the next one will be.

## ranking

Rank players by points, then by wins, then by name. Players with equal points and wins share a rank, and the next rank skips. Show each player's change since the previous ranking.

## event-emitter

A small store class with a generic state: read the state, change it with a function, and subscribe a listener that gets the new and the old state. Subscribing returns a function that ends it.

## word-stats

For a text, return the number of characters, words, sentences and paragraphs, the reading time in minutes, and the five longest words.

## budget-alert

Compare each category's spending with its monthly budget. Give a level, fine, near or over, the amount left, and a projected total for the month from the day and the days in the month.

## template-fill

Fill a template such as `Hello {{name}}, your order {{order.id}} is {{status}}` from nested values. Leave out a missing value and return the names that were missing.

## sort-table

A table of rows with text, number and date columns. Sort by several columns, each up or down, with empty cells last, and return one page of the rows with the total number of pages.

## poll

A poll with options and votes: a person may change their vote until it closes. Return the results with percentages that add up to exactly 100, and the winners, more than one when tied.
