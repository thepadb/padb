# Design guide

How the website looks and how to build pages in that look. Follow it for any UI work. The look is design F, "Workbench" (#43): a tool for people who browse and edit. Grey panes, white sheets of detail, teal links, highlighter yellow for the selection. ADR 0019 records the stack.

## Stack

* Tailwind CSS v4 for all styling; no other CSS but `src/styles.css`.
* Components follow shadcn/ui on Base UI: copied into `src/components/ui` and owned by us, then fitted to the tokens below. Add one with `pnpm dlx shadcn@latest add <name>` from `apps/website`; `components.json` picks Base UI.
* `cn()` from the `cn` package (shadcn's own) joins class names, later Tailwind classes winning.
* Icons from `lucide-react`, with `aria-hidden="true"` unless the icon is the only label.
* IBM Plex Sans (variable), self-hosted through Fontsource, is the only font. Never load fonts from a third party.

## Tokens

All colours, the font and radii are defined once in `apps/website/src/styles.css`: CSS custom properties on `:root` for light, overridden under `prefers-color-scheme: dark`, and exposed to Tailwind in `@theme inline`.

**No raw colours in components.** Never write a hex, `rgb()`, or a Tailwind palette colour (`bg-white`, `text-gray-500`, `text-red-600`). Use the token names, which switch with the theme:

| Token | Use for |
| --- | --- |
| `background` / `foreground` | Grey panes behind sheets; body text |
| `card` | Sheets, the header and footer, popovers |
| `primary` / `primary-foreground` | Links (teal), primary buttons, focus rings |
| `secondary` / `secondary-foreground` | Active nav items, quiet tinted fills |
| `muted` / `muted-foreground` | Hover fills; secondary text, notes, labels |
| `accent` / `accent-foreground` | Highlighter yellow: the current selection only |
| `destructive` / `destructive-foreground` | Errors; the button confirming something that can't be undone |
| `border`, `input`, `ring` | Dividers, field borders, focus |
| `status-operating`, `status-paused`, `status-stopped`, `status-none` | A Status's dot or mark: green, amber, red, grey; `statusTone` picks one |
| `overlay` | The dimmed page behind a dialog |
| `placeholder` / `placeholder-foreground` | A photo placeholder's tint and initials; the hue comes from the record's name |

A new colour is a new token, light and dark, added to `styles.css`, never a one-off. Dark follows the operating system; there is no manual switch.

## The shell

Every page renders inside `Shell` (`src/components/shell.tsx`), applied once in `__root.tsx`:

* **Header**: the PADB wordmark (links home) and, from `lg`, the top nav (`nav` labelled "Main"): Parks, then New Park for onboarded Contributors only (`canEdit`), then Review for Trusted Contributors and above (`canReview`). The active item uses `secondary`. At the right, a Sign in link, or once signed in, the account menu: an `Avatar` with the username's initial (the email's before onboarding), named "Signed in as" the email, opening a `DropdownMenu` of the username and email (truncated to fit), Your profile and Settings for onboarded Contributors only, and Sign out. The avatar shows from the server's render; it becomes a button once hydrated.
* **Browse tree**: on the left from `lg`, beside the sheet (below). Below `lg` it is hidden, and the bottom nav's Browse opens it (see Mobile).
* **Sheet**: the `main` landmark, a white card on the grey pane. A page renders its content straight into it and never adds its own `main`. Its `h1` is the page's name.
* **Footer**: licences and the link to the running commit (ADR 0011).
* A "Skip to content" link, the first thing focused, moves focus to the sheet.

The not found page renders inside the shell with a link home, so a bad link never strands anyone. A Removed record's page is the same, answered `410` as the API does, its `h1` "Removed" and its note "This Park was removed on {day}. The link is right, but it’s gone for good." (`Removed` in `src/components/not-found.tsx`), so a stored link is told apart from a wrong one (ADR 0012).

## Mobile

Below `lg`, the tree's breakpoint, the shell changes for phones. Every page works from 320px wide without scrolling sideways.

* **Bottom nav**: the "Main" `nav` moves to the bottom of the screen, in thumb reach, fixed over the page, which keeps room below the footer for it. Its items stack an icon over a label: **Browse**, **Parks** (active in `primary`), for onboarded Contributors only, **New Park**, and for Trusted Contributors and above, **Review**. Search joins with its own spec.
* **Browse**: a dialog titled "Browse" that fills the screen with the tree. It closes with Escape or its Close button, giving focus back to Browse, and by itself when a record is chosen or the screen widens past `lg`. It stays mounted once opened, so Parks it has loaded stay. The button appears only once the page has hydrated, since pressed before then it would do nothing.
* **Touch targets**: every link, button and field is at least 44px a side, stepping down to the desktop's denser sizes from `lg`: `touchHeight` for rows and buttons that grow, `h-11 lg:h-9` for fields. A link standing on its own, such as a breadcrumb, adds `touchTarget` to `textLink`; links within a sentence need not.
* Respect the safe areas: the bottom nav and Browse pad by `env(safe-area-inset-*)`.

## The browse tree

`BrowseTree` (`src/components/browse-tree.tsx`), a `nav` labelled "Browse", lets people move between records without going back to a list. The shell gives it to every page.

* **Levels**: for now only Parks, a list labelled "Parks", oldest first as `/v1/parks` gives them. Later specs grow it to the full order **Country → Destination → Park → Rides** (ADR 0009): a Country lists its Destinations (Resorts and Parks with no Resort), a Resort its Parks, a Park its Rides. Country comes once a countries endpoint exists. Areas never appear; they are not pages of their own.
* **Each level opens on demand**, fetched when opened. Levels open when the page loads (for now, the first page of Parks) are fetched on the server by the root route's loader, so nothing flickers in. The loader fetches once and the tree stays mounted, so Parks already loaded stay as people move between pages. "Load more" announces how many Parks it brought through a polite status.
* **Paging**: "Load more" under a level fetches its next page through a server function and appends it, through `usePages` (`src/lib/use-pages.ts`); when the last page arrives the button goes, and focus moves to the first record it brought.
* **Selection**: the record being viewed is the only row in `accent` (highlighter yellow), with `aria-current="page"`. It is matched by ID, so `/parks/<id>` without its slug still highlights. If its page of the level isn't loaded yet, it is shown after a `⋯` gap at the end of the level, where the oldest-first order puts it, taken from its own page's loader so it renders on the server too; once "Load more" brings it, it moves into place.
* **Failure**: the tree never takes a page down. If a page cannot be fetched, on the server or by "Load more", it says "Parks could not be loaded." in `destructive`, through the same polite status, and the button becomes "Try again".
* The button appears only once the page has hydrated, since pressed before then it would do nothing.
* Rows are plain links, one per record, truncated to one line; expanding a level is a button with `aria-expanded` once there are levels to expand.

## Page conventions

Shared text styles live in `src/components/text.ts`; use them rather than copying their classes.

* Headings: `pageHeading` for the `h1`, `sectionHeading` for a section's `h2`.
* Links in text: `textLink`, teal and underlined, so they don't rely on colour alone.
* Usernames: wherever one is shown, link it to the Contributor's profile with `ContributorLink` (`src/components/contributor-link.tsx`), a `textLink` within its sentence ("By coaster_fan").
* A link standing on its own: add `touchTarget`, 44px a side below `lg` (see Mobile).
* Quiet notes for empty data (`No Areas yet.`): `quietNote`, or `EmptyNote` on a sheet.
* Partial Dates are shown at their own precision, never padded (ADR 0010); use the `PartialDate` component (`src/components/sheet.tsx`), or `partialDateName` for plain text. In code a Partial Date is the `PartialDate` type from `src/lib/partial-date.ts`, which also reads, writes and names its parts (`parsePartialDate`, `formatPartialDate`, `monthName`); never split or pad one by hand.
* Country names: `countryName` and `countries` from `src/lib/country.ts`, never `Intl.DisplayNames`. The server and each browser carry different locale data, so text taken from it can differ between the server's render and the browser's, which breaks hydration.

## A record's sheet

A record's page (the Park page first; Rides and Resorts later) fills the sheet in this order, built from `src/components/sheet.tsx`:

1. **Breadcrumbs** (`Breadcrumbs`): the trail from the top-level list, e.g. Parks → the Park, the last item the page itself.
2. **Placeholder** (`Placeholder`): a tinted block with the record's initials where its photo will go, decorative and hidden from screen readers. A full-width 3:1 strip; from `xl` a square beside the sections, so nothing shifts when photos arrive.
3. **Name** (`RecordName`): the `h1`, with the status line under it (below), when the record has a Status History. Its `action` slot holds the pencil beside the name, `lineAction` the one beside the status line, and its children their editors.
4. **Details** (`Section` with `Facts`): the record's own facts, one labelled row each. For a Park, its country (coordinates join it with their own spec).
5. **Lists and histories**, each a `Section` ruled off from the one above with its count beside the title (none when empty, where the quiet note says so). For a Park: Areas as chips, then Status History and Name History side by side from `md`, as compact tables (`HistoryTable`) in the order saved (ADR 0010).
6. **Revisions** (`RevisionList` in `src/components/revision-list.tsx`, leading with the author), last, for anyone to read: a `Section` with no count, as it's paged, holding a list labelled "Revisions", newest first as `/v1/parks/{id}/revisions` gives them, Pending ones included (ADR 0012). Each says who saved it ("By coaster_fan", the username linked to their profile), its state at the right in words with an icon beside it, hidden from screen readers ("Awaiting review" in italics with a clock, "Accepted" with a tick, "Rejected" with a cross, "Withdrawn" with an undo arrow, through `revisionStateName`), so states never differ by colour alone; then the day it was saved (`savedOn`), who erased it and when if an Admin Delete did ("Deleted by admin on 4 December 2026", the username linked), any reason it was Rejected on a line of its own ("Reason: Vandalism") and any Superseded fields (`supersededNote`). "Load more" follows, as in "Your Revisions", moving focus to the first Revision it brings.

* Dates go through `PartialDate`, which shows a Partial Date at its precision and an unknown one as "Unknown"; a Status through `StatusName`, its dot beside its name.
* An empty section keeps its heading and says so with a quiet note (`EmptyNote`), e.g. `No Areas yet.`, so the sheet's shape never changes.

## A list of records

The Parks list (`src/routes/parks.index.tsx`) is the pattern for lists of records.

* **Cards**: a grid of cards, each one link to its record: the `Placeholder` with the record's initials as a square, then its name, its country and its current Status (`StatusName`). Never Preview Cards on grids (#43).
* **Filter**: a `select` labelled "Country", customisable (`appearance: base-select`) where the browser supports it and native elsewhere, listing every country the API accepts (`countries` in `src/lib/country.ts`) with its `flag` emoji on the left, hidden from screen readers, and "Every country" first. The choice is kept in the URL (`?country=GB`) and fetched on the server, so a filtered list can be linked and renders without JavaScript; before hydration it is a GET form with a "Show" button. A country the API would refuse shows every country. An empty list says so: "No Parks in Antarctica yet."
* **Paging**: "Load more" works as in the browse tree, through `usePages` (`src/lib/use-pages.ts`): it appends the next page, says how many it brought or that Parks could not be loaded through a polite status, becomes "Try again" on failure, goes with the last page and moves focus to the first record it brought. Changing the filter starts again from the first page.

## Status line

One line under a record's name saying what it is now and since when, worked out from its Status History by `statusLine` (`src/lib/status.ts`). The Park page and the Preview Card use it; never word it by hand. Entries are read in the order saved, the last one current:

* **Operating ever since it first operated**: "Operating since 1980", the date it first operated.
* **Operating again after any other Status**: "Reopened 2005, originally opened 1971": its latest operating entry, then when it first operated. Any Status but operating (refurbishing and SBNO included) is closed in effect, since nobody could ride or visit; only Statuses after it first operated count.
* **Another ongoing Status** (refurbishing, SBNO, under construction, announced): "Refurbishing since April 2025, opened 1979".
* **A final Status** (closed, demolished, relocated), without "since": "Demolished 2009, opened 1971".
* **Never operated**: the current Status alone, with no opening, e.g. "Under construction since 2024".
* An entry with no date drops its date part ("Demolished, opened 1971"; an undated first opening drops ", opened ..." altogether). No Status History, no line.
* Dates are Partial Dates at their own precision, never padded (ADR 0010). The line is plain muted text; a Status's dot belongs to `StatusName`, not here.

## Preview Card

`PreviewLink` (`src/components/preview-card.tsx`) is a link to another record within a page, e.g. a Ride's Park or a Park's Resort, that shows a Preview Card of that record. Its `render` is the link itself, e.g. a `Link`; its `preview` is what the card shows, by the record's kind (`Preview`), so a Ride can only show facts. It is shown on the components page with made-up data until pages link to other records.

* **Never on grids**: a list's cards already show the record, so they stay plain links.
* **Opens** while the link is hovered (after 300ms) or focused by keyboard; Escape, or moving away, closes it. It holds nothing to focus, so it never traps or takes focus.
* **On touch** it does nothing: tapping follows the link.
* **Shows**, in order: the `Placeholder` (16:9), the record's name, its status line (`statusLine`, when it has a Status History), then its children: up to 3 by name and "+N more" for the rest (`previewChildren` in `src/lib/preview.ts`). A Resort's children are its Parks then its Hotels, a Park's its Rides. With no children the list is left out, not replaced by a note.
* **A Ride** has no children, so it shows facts instead: its Park, Manufacturer and Category.
* A popover like the others (`popoverSurface` from `src/components/ui/popover.tsx`), kept 8px from the screen's edges; its name is plain text, not a heading, so the page's headings stay in order. It is a group labelled "Preview of" the record's name.

## Forms

The form components live in `src/components/ui`, added with the shadcn CLI (see Stack) and fitted to F, and are shown together, with the Preview Card, Delete account, Ban, Role, Review standing and the terms dialog, on the **components page** (`/dev/components`), which exists only in development: a production build answers 404 there and leaves its code out. Look there before building a form, and add a new component to it. A component there whose action changes anything takes what it sends as a prop (`send`, `accept`), and the page passes one that changes nothing.

| Component | Use it for |
| --- | --- |
| `Button` | Any action, at its `default` size. With `focusableWhenDisabled` it stays focusable and still looks disabled. `default` (teal) for the one main action of a form, e.g. Save; `outline` for those beside it, e.g. Cancel; `ghost` for a quiet action in a row or toolbar, e.g. a pencil; `destructive`, solid red, only for the button confirming something that can't be undone, e.g. Delete account in its dialog. shadcn's other variants and sizes are unused so far, and its smaller sizes are under 44px: use them only from `lg`. Never a link styled as a button, or a button for going somewhere. |
| `Field`, with `FieldLabel`, `FieldDescription` and `FieldError` | Wrapping every control: its `name` matches the form's errors to it. A label always; a description for a hint the label can't give; an error for anything that can be wrong. Built on Base UI's `Field`, unlike shadcn's plain markup, so Base UI links the label, description and error to the control (`aria-describedby`) and marks it `aria-invalid`. Keep it that way when pulling in fixes from shadcn. |
| `Avatar`, with `AvatarFallback` | A person, as their initial on `secondary` until there are pictures; `aria-hidden`, since what it sits in names them. |
| `DropdownMenu`, with `DropdownMenuTrigger`, `DropdownMenuContent`, `DropdownMenuGroup`, `DropdownMenuLabel`, `DropdownMenuItem` and `DropdownMenuSeparator` | A short list of actions behind one button, e.g. the account menu. Pass `align="end"` when the trigger sits at the right. Items are 44px tall below `lg` and filled with `muted` when highlighted, never `accent`. An item that goes somewhere renders a `Link` (`render={<Link to="/settings" />}`). |
| `Input` | Free text, e.g. a name or a website. |
| `Select`, with `SelectTrigger`, `SelectValue`, `SelectContent` and `SelectItem` | One of a short fixed list, about a dozen or fewer, e.g. a Status. Pass `alignItemWithTrigger={false}` to `SelectContent` so the list opens below the field. `StatusSelect` (`src/components/status-select.tsx`) is one for a Status. While its list is open, Base UI's focus guards around it are focusable yet `aria-hidden`, which axe flags as `aria-hidden-focus`, even with `modal={false}`: a known Base UI limitation, so run axe with the list closed, never by disabling the rule. |
| `Tabs`, with `TabsList`, `TabsTrigger` and `TabsContent` | Views of one page's content, side by side, e.g. the review page's Pending tab. Give `TabsList` an `aria-label`; the arrow keys move between tabs. Tabs are 44px tall below `lg`, the active one a `card` chip on `muted`. |
| `Checkbox` | A yes or no, e.g. accepting the contributor terms. Inside its `FieldLabel` (`flex items-center gap-3 font-normal`) before the label's words, so clicking either ticks it, and with `aria-labelledby` set to the label's `id`, since Base UI links them only once hydrated; its tappable area reaches 44px below `lg`. |
| `PartialDatePicker` (`src/components/partial-date-picker.tsx`) | A Partial Date, e.g. when a Status began. Never a text input or a native date input for one. See below. |
| `Combobox`, with `ComboboxInput`, `ComboboxContent`, `ComboboxEmpty`, `ComboboxList` and `ComboboxItem` | One of a long fixed list, filtered as you type, e.g. a country. Its button stays out of the tab order, as in WAI-ARIA's combobox pattern; ↓ opens the list. `CountryCombobox` (`src/components/country-combobox.tsx`) lists every country the API accepts with its flag, and submits its code. Never for free text. |
| `AccountForm` (`src/components/account-form.tsx`), with `AccountAlert` and `AccountStatus` | An email, a password or both, for every account page: signing up and in, asking for a sign-in link or a password reset, choosing a new password, and changing one in settings (`password="change"`, asking for the current one first). Email is a text input with `inputMode="email"`, not `type="email"`, so our message shows when it's wrong rather than the browser's. A failure the server reports, e.g. a wrong password, shows above the button as a `role="alert"`, never beside a field it can't pin on. A page's own failure, e.g. a used-up emailed link, uses its `AccountAlert`; a confirmation, e.g. a changed password, an `AccountStatus` (`role="status"`). |
| `dialogBackdrop` and `dialogPopup` (`src/components/dialog.ts`) | Every dialog's dimmed page and centred panel; add the panel's width and layout. |
| `UsernameField` (`src/components/username-field.tsx`) | A Contributor's username, on the welcome page and in settings, checked first with `usernameProblem` (`src/lib/username.ts`). |

### The Partial Date picker

`PartialDatePicker` picks a Partial Date without typing it, and saves it at the precision known (ADR 0010). Its value in and out is a Partial Date as the API takes it (`"1994"`, `"1994-07"`, `"1994-07-04"`), or null for none: controlled with `value` and `onValueChange`, or holding its own from `defaultValue`. Inside a `Field` it is that field's control, so the label names it (with the date after), the description and error are linked to it, and `Form` reads its value by `name`.

* **Trigger**: a field-like button showing the saved date at its precision (through `partialDateName`), or "Choose a date". It opens a popover (`Popover` from `src/components/ui/popover.tsx`).
* **Drill**: years, then months, then days, each a fixed grid. The title says what to do next ("Choose a month, or save").
* **Trail**: the date so far, as en-GB writes it ("4 July 1994"), each part a button, 44px a side below `lg`; clicking one removes it and anything finer.
* **Years**: a decade at a time, a year either side filling the 4 x 3 grid, this year in teal; ‹ and › step a decade. The decade heading zooms out to decades, a century at a time; choosing a decade zooms back to its years. After the year is removed, the years open where it was. Only years 1 to 9999 can be picked, as the API accepts; cells and steps beyond them are disabled.
* **Days**: Monday first, always six weeks of rows; choosing the chosen day again removes it.
* **Clear, Undo and Save**: Clear empties the draft; Undo steps back through every change, a Clear or a removal included; Save works at any level and is only enabled when the draft differs from what is saved. Nothing changes until Save: Escape or clicking away keeps the saved date, and each opening starts afresh from it.
* **One size**: `19rem` wide, the same height at every level and month, so it never jumps about.
* **Keyboard**: each grid is one Tab stop (the chosen cell, else this year, else the first); the arrow keys move within it, Home and End to its ends. When the focused cell, trail part or decade heading goes, focus moves to the new grid, never out of the picker. Clear, Undo and Save stay focusable when disabled, so focus never drops to the page.
* **Touch**: its cells fill a fixed grid, so at 320px a day is about 40px a side, short of 44px but well over WCAG 2.2's 24px; the footer buttons keep 44px.

* Build forms with Base UI's `Form`, passing errors through its `errors` prop so each `FieldError` shows its own; `noValidate`, so the browser's own bubbles never appear.
* Errors say how to fix the problem ("Enter the Park’s name."), under the field in `destructive`, the field's border with them. Never colour alone.
* Fields are `h-11 lg:h-9` and buttons 44px tall below `lg`, like every touch target (see Mobile). A control that looks like a field but isn't an `Input`, such as the Partial Date picker's trigger, takes `inputBox` from `src/components/ui/input.tsx`.
* A submit button appears only once the page has hydrated, since pressed before then it would do nothing.

## Editing in place

A record's facts are edited on its sheet, never on a separate edit page, from the form components above. Only onboarded Contributors (`canEdit` in `src/lib/viewer.ts`) see a pencil or "New Park"; signed out, the sheet is read-only. Built for a Park's name, Status and country (`src/components/park-editors.tsx`), and its Areas, Status History and Name History (`src/components/park-list-editors.tsx`). Each save is one Revision.

* **Pencil**: a `ghost` icon `Button` beside the fact, labelled "Edit" and the fact ("Edit name", "Edit Status", "Edit country"), 44px a side below `lg`, shown only once hydrated. A list's pencil sits beside its section's title (`Section`'s `action`), labelled for the section ("Edit Areas", "Edit Status History"). Cancel or a save gives focus back to it.
* **Editing** opens the fact's form in place, its field focused, with the current value struck through (`del`, read as "Currently ...") beside the new one, then Save and Cancel. A save by a Contributor past review goes live straight away: the page's data reloads and the sheet shows the change without leaving the page. One by a Contributor in review is Pending (ADR 0013): the editor closes, the sheet stays as it was, and its notice says the change awaits review (below).
* **Errors**: the API's refusals appear beside the fact being edited, through the form's `errors`, worded to say how to fix them ("Enter the Park’s name.", "Choose the Park’s country.", "Enter the Area’s name."); `saveErrors` in `src/lib/park-save.ts` matches each to its fact, and to the entry too when the API names one (`areas[2].name`), so a list shows it beside that entry. A refusal of the whole save, such as "This save changes nothing" or a ban, shows above Save as a `role="alert"`, through `SaveButtons` (`src/components/save-buttons.tsx`), which `/parks/new` shares.
* **Name**: the pencil asks "How did the name change?": "It was renamed" adds a Name History entry, its name prefilled with the current one and its First used date empty; "Fix a mistake" corrects the last entry, name and date. See ADR 0018.
* **Country**: the `CountryCombobox`, starting on the current country.
* **Status**: the pencil beside the status line asks "How did the Status change?": "The Status changed" adds a Status History entry, its Status left to choose and its date empty; "Fix the current one" replaces the last entry, starting on its Status and date. The status line is what's struck through. Saving without a Status asks for one ("Choose a Status.") without sending.
* **Lists** (Areas, Status History, Name History): the pencil replaces the section's content with its entries, each a group ("Area 2", "Entry 2") holding its fields and, at its end, ↑ and ↓ to move it (histories only, since they keep the order saved, ADR 0010) and × to remove it, then "Add an Area" or "Add an entry", then Save and Cancel. An entry changed from what was saved shows that struck through above its fields. Opening focuses the first entry's first field; adding focuses the new entry's; moving keeps focus on the moved entry's arrow, or the other arrow once it reaches an end; removing focuses the next entry's ×, else the one before, else Add. Each says what happened through a polite status ("Moved to 2 of 3."). Moving, adding or removing clears errors, which name entries by position. Areas keep their IDs across saves, so a rename is never a remove and an add (ADR 0012). The Name History's last entry can't be removed, since it is the Park's name (ADR 0018): its × stays focusable but disabled, described by a note saying so.
* **Changed terms**: a Contributor on an older version of the contributor terms (`needsTerms` in `src/lib/viewer.ts`) still sees pencils, but a pencil, or a save refused with `terms_outdated`, opens a dialog titled "The contributor terms have changed" over the sheet (`useTermsGate` in `src/components/terms-gate.tsx`, mounted once in `__root.tsx`): the terms' words, then "Accept and continue" and Cancel. Accepting carries on with what it interrupted, opening the editor or sending the save again, so nothing typed is lost; Cancel leaves the sheet as it was, focus back where it was. See ADR 0013.
* **Awaiting review**: under the name, a `secondary` block (`role="status"`, hidden while empty) tells the signed-in Contributor they have Pending Revisions for this record, counted by `pendingNotice` in `src/lib/revisions.ts` ("Your edit to this Park is awaiting review. Until it’s accepted, only you know about it."). It's always in the page, so a save that adds to it is announced. Every save, Areas included, is Pending or live by the Contributor's own review state.

### Creating a record

`/parks/new` is an empty sheet in edit mode: breadcrumbs, the `h1` "New Park", then the name, country, and the first Status with its Partial Date, in the sheet's own order. Saving lands on the new Park's page; errors show beside their facts as above. A Contributor in review's new Park has no page until it's accepted, so saving lands on "Your Revisions" in settings (`/settings?created=pending#your-revisions`), which says it's awaiting review. Signed out, it goes to sign-in and back; signed in but not onboarded, to the welcome page; on older contributor terms, to `/accept-terms` and back.

### Accepting changed terms

`/accept-terms` is the dialog's page, for pages that are themselves an edit, such as `/parks/new`: the `h1` "The contributor terms have changed", the version, the terms' words (`ContributorTerms`, shared with `/terms`), then the dialog's "Accept and continue" (`AcceptTermsForm`), which records the current version and returns to its `redirect`. Anyone not on older terms goes straight to `redirect`.

## Review

`/review` (`src/routes/review.tsx`) is for Trusted Contributors and above (`canReview` in `src/lib/viewer.ts`); anyone else is sent home. Under the `h1` "Review", `Tabs` labelled "Revisions to review" hold its lists, each with "Load more" as in the browse tree (`src/components/review-queue.tsx`), and each kept mounted, so what was done on one stays when switching back: **Pending**, the Pending Revisions oldest first, a list labelled "Pending Revisions" (`PendingRevisions`); and **Recent**, Accepted Revisions most recently Accepted first, a list labelled "Recent Revisions" (`RecentRevisions`), so bad edits that went live can be spotted and Rejected; and **Rejected**, Rejected Revisions most recently Rejected first, less Withdrawals, a list labelled "Rejected Revisions" (`RejectedRevisions`), so reviewers see each other's Rejections and why. Once something is Accepted from Pending, opening Recent loads it afresh; once something is Rejected on either, opening Rejected does. Pending and Recent leave out Revisions erased by an Admin Delete (ADR 0003), as nothing in them can be reviewed.

* **Each Revision** is a bordered block named by its `h2`: the record's name ("A removed Park" when its record has gone and the Revision doesn't name it), a link to its sheet while it exists (a creation's once Accepted, until Rejecting it removes it), with "New Park" beside a creation; then "By" its Contributor, their username linked to their profile, with their counts (`contributorStanding`, "3 Accepted, 1 Rejected") and the day it was saved (`savedOn`), and on Recent, Accepted (`acceptedOn`).
* **Promote**, an `outline` button beside "By", for Moderators and Admins (`canAccept`) when the Contributor is in review (the API's `in_review`) and isn't the reviewer, shown once hydrated; its name adds the username ("Promote coaster_fan"). Once it answers, it goes from every Revision of theirs, on either tab, focus moves to the block, and its polite status says "{username} has passed review. Their next save goes live; these Revisions stay Pending."; a refusal shows in `destructive` (ADR 0013).
* **Fields**, each an `h3` in the sheet's order (`reviewFields` in `src/lib/review.ts`): a value as Before, Proposed and Current, Proposed in medium weight, "None" before a creation and "None yet" for a record that doesn't exist yet, A list (Status History, Name History, Areas) entry by entry ("Added entry 3:", "Changed entry 1: X → Y", "Removed:" struck through), then "Current:" the list as it is now. Either ends "(changed since, so it would be skipped)" when the API's `superseded_fields` says Accepting would skip it. On Recent, Proposed is After, and either ends "(changed since, so Rejecting leaves it)" when the API's `kept_fields` says Rejecting would leave it as it is, or `superseded_fields` that it was never applied.
* **Accept**, the block's `default` button, for Moderators and Admins (`canAccept`) on others' Revisions only, but not one whose record has gone, shown once hydrated. When every field would be skipped (`appliesNothing`), a note above it, which describes it, says "Every change here has been changed since, so Accepting applies nothing. It still counts towards {username} passing review." Once it answers, the button goes, focus moves to the block, and its polite status says "Accepted.", with any Superseded fields (`supersededNote`); a refusal shows in `destructive` above it.
* **Reject**, an `outline` button after Accept, for everyone on the page, shown once hydrated: on others' Pending Revisions, and on any on Recent, the reviewer's own too, but one whose record has gone, and an Accepted creation only for Moderators and Admins, as Rejecting it Removes the record. On Recent, when every field would be left as it is, a note above it, which describes it, says "Every change here has been changed since, so Rejecting sets nothing back. It still counts against {username}." It opens a form labelled "Reject" in place of the buttons, its field focused: an optional "Reason" of up to 500 characters (`maxReasonLength`), described "Optional. {username} and anyone else can read it."; for an Accepted creation, a note that describes the `destructive` Reject says "This created {name}, so Rejecting it removes {name} for everyone. Its later Revisions stay." (ADR 0012); then a `destructive` Reject and Cancel, which gives focus back to Reject. Once it answers, focus moves to the block, whose polite status says "Rejected." ("Rejected. {name} is removed." for an Accepted creation), with any fields left as they are (`keptNote`: "Left as it is, as it changed since: Country."), then any reason on a line of its own in normal weight ("Reason: Vandalism"), as Your Revisions shows it; a refusal shows in `destructive` above the form's buttons.
* **On Rejected**, each Revision is read only, with no Accept, Reject, Promote or Demote. Under its saved and Accepted days, in medium weight, who Rejected it and when ("Rejected by coaster_fan on 4 December 2026", the username linked to their profile, a deleted account by its `deleted-` username); then "Accepted, later Rejected" when it had been Accepted; any fields left as they were (`keptNote`); and "Reason: …" when one was given. Its fields follow, as on Recent once Accepted ("After", "(changed since, so Rejecting left it)"), else as Proposed. One erased by an Admin Delete (the API's `erased_at`, ADR 0003) has "Deleted" beside its name ("A deleted Park" when nothing names it), shows the Delete's public reason, and shows no changes.
* **Withdraw** takes Reject's place on the reviewer's own Pending Revisions: an `outline` button that Withdraws it at once, with no reason, as "Your Revisions" does. Focus then moves to the block, whose polite status says "Withdrawn."
* **Demote**, an `outline` button after Reject on Recent, for Moderators and Admins when the Contributor has passed review, isn't the reviewer and has an account (the API's `has_account`; not the system Contributor, nor a deleted one), shown once hydrated, and still once the Revision is Rejected, as a bad edit is often why; its name adds the username ("Demote coaster_fan"). Once it answers, it goes from every Revision of theirs, focus moves to the block, and its polite status says "{username} is Demoted. Their next save will be Pending."; their Pending Revisions then offer Promote again.

## A Contributor's profile

`/contributors/$username` (`src/routes/contributors.$username.tsx`) is anyone's public profile, read from `/v1/contributors/{username}` (ADR 0014), for anyone to read. The `h1` is the username as the API gives it, then a quiet line with their role in medium weight when it's above Contributor (`roleTitle` in `src/lib/contributors.ts`: "Moderator."), and when they joined (`joinedOn`: "Joined 3 December 2026"). Then their Revisions, the same `RevisionList` as a sheet's, leading with each one's record instead of its author: the record's name linked to its sheet (`revisionRecordName`: "A removed Park" when nothing names it, "A deleted Park" once an Admin Delete erased it), a link standing on its own. A Pending creation's Revisions aren't listed, as its record doesn't exist yet. An unknown username is the not found page, answered `404`.

* **Moderation**, for Moderators and Admins only (`canAccept`), read from the internal `/contributors/{username}/moderation`, so nobody else's page ever holds a ban (ADR 0014): a `Section` before the Revisions holding `BanControls` (`src/components/ban-controls.tsx`), which says "Not banned." or "Banned on 3 December 2026 by coaster_fan. Their saves are refused until they’re unbanned." (`bannedOn`, the username linked to their profile; `system` for a ban from the command line). Not shown on an account with no person behind it (the system Contributor, a deleted one), which can't be banned.
* **Ban** and **Unban**, `outline` buttons named with the username ("Ban coaster_fan"), shown once hydrated and only when the API's `can_ban` says the viewer may: a Moderator on a Contributor or Trusted Contributor, an Admin on anyone, never on themselves (ADR 0013). Ban opens an alert dialog titled "Ban coaster_fan?", saying they can still sign in and read but every save is refused until they're unbanned, then a `default` Ban, as a ban can be undone, and Cancel, which gives focus back to Ban; never a browser `confirm`. Unban needs no confirming. Once either answers, the profile reloads, focus moves to the section and its polite status says "coaster_fan is banned. Their next save will be refused." or "coaster_fan is no longer banned. Their next save will succeed."; a refusal shows in `destructive`.
* **Role**, after Ban (`RoleControls` in `src/components/role-controls.tsx`): to Moderators and Admins, who last changed the role and when, once anyone has ("Role changed on 3 December 2026 by coaster_fan.", `roleChangedOn`, the username linked; `system` from the command line). Only Admins, once hydrated and only when the API's `can_change_role` says so (never on their own profile, ADR 0013), get a `Select` labelled "Role" listing the four roles by name (`roleName`). Raising a role changes it at once; lowering one (`lowers`) first opens an alert dialog titled "Make coaster_fan a Contributor?", saying they can no longer do what their current role may from their next request, and that their edits stay and an Admin can raise it again, then a `default` "Lower role", as it can be undone, and Cancel, which leaves the role as it was. Either way focus ends on the select, the profile reloads and its polite status says "coaster_fan is now a Moderator. It takes effect from their next request."; a refusal shows in `destructive`.
* **Review standing**, after Role (`ReviewStandingControls` in `src/components/review-standing-controls.tsx`): to Moderators and Admins, whether the account is in review (the API's `in_review`): "In review. Their saves are Pending until they pass." or "Passed review. Their saves go live." Then, once hydrated and never on their own profile, as on the review page, an `outline` **Promote** while they're in review, or **Demote** once they've passed, named with the username ("Promote coaster_fan"), calling the same promote and Demote as the review page (`src/lib/moderation.ts`, ADR 0013). Promote needs no confirming. Demote opens an alert dialog titled "Demote coaster_fan?", saying their saves are Pending from their next one until enough are Accepted or a Moderator or Admin promotes them, and that their edits stay, then a `default` Demote, as it can be undone, and Cancel, which gives focus back to Demote; never a browser `confirm`. Once either answers, the profile reloads, focus moves to the block and its polite status says "coaster_fan has passed review. Their next save goes live; any Pending Revisions stay Pending." or "coaster_fan is Demoted. Their next save will be Pending."; a refusal shows in `destructive`.

## Settings

`/settings` is where a Contributor changes their account, one `Section` each: their username (the same rules and messages as the welcome page), their password (an `AccountForm`, which signs them out everywhere else), their passkeys (`Passkeys` in `src/components/passkeys.tsx`: a list labelled "Your passkeys", each with its name, when it was added and an `outline` Remove, then a form with an optional Name and "Add a passkey"; removing one moves focus to Add), and Sign out everywhere, an `outline` `Button` ending every session, this one too. Then "Your Revisions" (`YourRevisions` in `src/components/your-revisions.tsx`): a quiet note, "Anyone can read these on your profile, except a new Park’s until it’s accepted.", "your profile" linking to their profile; a list labelled "Your Revisions", newest first, each with the record's name, its state ("Awaiting review", "Accepted", "Rejected"), the day it was saved, any reason it was Rejected and any Superseded fields, and on a Pending one an `outline` Withdraw, which Rejects it as its author: once it answers, its state reads "Rejected", focus moves to it and its polite status says "Withdrawn.", or a refusal shows in `destructive`; then "Load more", which moves focus to the first Revision it brought; with none, "You haven’t made any edits yet." Last, Delete account (`DeleteAccount` in `src/components/delete-account.tsx`, also under the welcome page's form, where a deletion that failed part way lands), an `outline` `Button` opening an alert dialog titled "Delete your account?" that says first what stays (any edits they've made, under a `deleted-` username) and what goes (email, password, passkeys, every session), then a `destructive` "Delete account" and Cancel; a session made over a day ago is refused with a "Sign in again" link to sign-in and back; it can't be closed while it deletes, and once done it signs them out on the home page. A change that saves says so under its form through a polite `role="status"`. Sign-in has "Sign in with a passkey" under its form, an `outline` `Button`; sign-up never offers one, since nobody signs up with a passkey. A username change on older contributor terms asks for them in the terms dialog first, then carries on. Signed out, it goes to sign-in and back; signed in but not onboarded, to the welcome page.

## Accessibility bar

WCAG 2.2 AA, in light and dark.

* Landmarks (`banner`, `nav` with a label, `main`, `contentinfo`) and one `h1` per page, with headings in order.
* Every interactive element reachable by keyboard and visibly focused; the global focus ring uses `ring`.
* Text and controls meet AA contrast in both themes; check new tokens in both.
* Never convey meaning by colour alone (e.g. a Status dot has its name beside it).

## Tests

* `just test-e2e` runs Playwright with axe. It starts Postgres, empties a `padb_e2e` database, and runs an API and website of their own (ports 3197 to 3199), so it never touches dev data or tests another checkout's running site. Put specs in `apps/website/e2e`.
* Import `test` and `expect` from `e2e/test.ts`, not `@playwright/test`: it fails any test whose page hydrates differently from how the server rendered it.
* Add the data a page needs with `addPark` from `e2e/seed.ts`, which saves as the system Contributor through `padb-api system` (ADR 0014). Names get a random suffix, so tests can run in parallel; never rely on the database being empty.
* Every page gets `expectShell` and an axe check in light and dark with `expectAccessible`, both from `e2e/expectations.ts`; set the theme with `page.emulateMedia({ colorScheme })`.
* `e2e/components.spec.ts` tests the components page; test a new component there, and through the pages that use it.
* Sign up, verify and onboard through the pages with the helpers in `e2e/accounts.ts`, e.g. `onboard`.
* `e2e/mobile.spec.ts` checks pages at 320px with touch: no sideways scrolling, 44px touch targets, the bottom nav and Browse. Add a new page to its list.
* `just test-unit` runs Vitest on `src/**/*.test.ts`, for pure functions.
* Test what a person sees (roles, names, text), never markup or class names. No screenshot comparisons.
