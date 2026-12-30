# The pages

React 19, Vite 8, Tailwind 4, TanStack Query, React Router. The look is Baize: `DESIGN.md`, then `src/styles/`.

## How to build a page

1. Your file is there already: `src/pages/staff/<Page>.tsx`, with its address in `src/routes.tsx`. Wrap it in `<StaffPage title="Money">` (bar, name, sign-in check, `useMe()`); sign-in and password use `<Page>`. Bring exactly one `<h1>`.
2. Read with `useQuery({ queryKey, queryFn: () => api<Desk>('/api/staff/desk', { background: true }), refetchInterval: 5000 })`. Change with `const send = useSend<PaymentRecord>()` and `send.mutate({ path, body, secondStep })`: the Idempotency-Key is made, kept and renewed for you. `send.error` is an `ApiError` with `code`, `message`, `fields`, `data`.
3. Pieces in `src/ui/`: `Card on="green|navy|cream"`, `Ledger`, `Letter`, `Envelope`, `Mark` (state in a list), `Table` (lists on cream, figures `className="num"`), `Choice` and `Piece` (face up when chosen), `Button look="main"` once a view (`main-on-paper` on cream, `busy="Saving"` while it works), `CopyButton`, `SaveButton` (puts a file from the server on the device), `Field`, `FileField`, `Check` (`off="why"` switches it off and says the reason), `Dialog`, `Panel` (beside the desk, which stays in use), `Loading`, `Message` (empty), `Problem` (nothing came), `Warning` (a press failed), `Stale` (old list; switch changing buttons off on `query.isRefetchError`).
4. Forms: `const form = useForm(schema)`; a zod key is the field's name in the request (`company.tin`). `form.read()` gives clean values or marks the first wrong field; `form.mark(error.fields)` does it for the server's answer. The rules of the common fields are in `lib/fields.ts`.
5. Words: `lib/format.ts` has `peso`, `when` ("Sat 6 Mar, 7 to 8 PM"), `time`, `dayWord`, `tied` ("Court 2" stays on one line). Time comes from `useNow()`, never from `Date.now()`.
6. Tailwind knows only the tokens: `gap-frame`, `p-3` is 22px, `md:` 768, `lg:` 1024. Words take `text-ink`, `text-ink-soft`, lines `border-edge`. Measures for one page go into `src/styles/pieces.css`. A shadcn part may be added to `src/ui/`, but not its dialog, sheet, select or menu: they write a `<style>` that our content policy refuses.
7. Prove it: add each state to `tests/<part>.screens.spec.ts` with `screens([{ name, path, prepare, says }])`, each name beginning with its page (`desk-empty`), and typed answers from `tests/fixtures.ts`. The clock of the page starts at `NOW` and runs, so do not wait for one exact second. The run opens it at 360, 768 and 1280 pixels, one test each (`desk-empty-360`), checks look and accessibility, and puts pictures into the artifacts `screens-1` to `-3`. `gh run download <run> -p "screens-?"` and look at them. Behaviour goes into `tests/<part>.spec.ts`, named after the row: `[screen-desk] …`.

## What keeps the first page fast

A player on slow mobile data sees the hours and the photo of `/` within 2.5 seconds, and the first visit weighs at most 600 KB. `tests/speed.ts` measures it and prints when each file arrived. So:

- `/` has its code in the first script, every other page is a file of its own (`later(…)` in `src/routes.tsx`). What `main.tsx`, `Home.tsx` or `Layout.tsx` import, every first visitor waits for.
- `public/first.js` asks for the venue, today's hours and the photo while the app is still on its way. If `/` ever needs another answer first, add it there.
- The letters come in three files a typeface: the characters of nearly every page, the peso sign, all others. `assets/cut-fonts.py` makes them.
- The textures load last (`src/ui/Page.tsx`).

`npm run lint`, `typecheck` and `test` are fine on this computer. `build` and `screens` run on the runner.
