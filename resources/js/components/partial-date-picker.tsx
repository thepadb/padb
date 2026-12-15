// Picks a Partial Date without typing it: a year, then a month, then a day, saved at any of them. See ADR 0010
import { Field as FieldPrimitive } from '@base-ui/react/field';
import { cn } from 'cn';
import { CalendarIcon, ChevronLeftIcon, ChevronRightIcon, Undo2Icon } from 'lucide-react';
import type * as React from 'react';
import { createContext, useContext, useEffect, useRef, useState } from 'react';
import { touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { inputBox } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover';
import {
    choose,
    clear,
    type DatePart,
    draftLevel,
    draftValue,
    firstWeekday,
    lastYear,
    type PartialDateDraft,
    remove,
    startDraft,
    undo,
} from '@/lib/partial-date-draft';
import { daysIn, earliestYear, latestYear, monthName, type PartialDate, partialDateName } from '@/lib/partial-date';

type PartialDatePickerProps = {
    /** A Partial Date (`1994`, `1994-07` or `1994-07-04`), or null for none; leave out to let the picker hold it */
    value?: PartialDate | null;
    defaultValue?: PartialDate | null;
    onValueChange?: (value: PartialDate | null) => void;
    /** Submits the Partial Date with its form, as the API takes it, or empty for none */
    name?: string;
    placeholder?: string;
};

/**
 * A field-like button that opens the picker. Inside a `Field`, its label, description and error are linked to it.
 * Nothing changes until Save; closing any other way keeps the saved Partial Date.
 */
export function PartialDatePicker({
    value: valueProp,
    defaultValue = null,
    onValueChange,
    name,
    placeholder = 'Choose a date',
}: PartialDatePickerProps) {
    const [held, setHeld] = useState(defaultValue);
    const value = valueProp === undefined ? held : valueProp;
    const [open, setOpen] = useState(false);
    const [draft, setDraft] = useState(() => startDraft(value));
    // Counts openings, so each starts afresh, even one while the last is still closing
    const [openings, setOpenings] = useState(0);
    const popup = useRef<HTMLDivElement>(null);
    const save = () => {
        const saved = draftValue(draft);
        setHeld(saved);
        onValueChange?.(saved);
        setOpen(false);
    };
    return (
        <Popover
            open={open}
            onOpenChange={next => {
                if (next) {
                    setDraft(startDraft(value));
                    setOpenings(n => n + 1);
                }
                setOpen(next);
            }}
        >
            <PopoverTrigger
                render={props => (
                    // Field's control, so a Field labels, describes and validates it, and a Form reads its value
                    <FieldPrimitive.Control
                        {...props}
                        name={name}
                        value={value ?? ''}
                        render={control => (
                            // Named by the label and its own text, so the date is read out with it
                            <button
                                {...control}
                                type="button"
                                name={undefined}
                                aria-labelledby={
                                    [control['aria-labelledby'], control.id].filter(Boolean).join(' ') || undefined
                                }
                            />
                        )}
                        className={cn(inputBox, 'flex items-center justify-between gap-2 text-left')}
                    >
                        {value ? partialDateName(value) : <span className="text-muted-foreground">{placeholder}</span>}
                        <CalendarIcon aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
                    </FieldPrimitive.Control>
                )}
            />
            {name && <input type="hidden" name={name} value={value ?? ''} />}
            <PopoverContent
                ref={popup}
                align="start"
                sideOffset={6}
                initialFocus={() => activeCell(popup.current)}
                // One size at every level, so it never jumps about
                className="block w-[19rem] p-3"
            >
                <Picker key={openings} draft={draft} setDraft={setDraft} open={open} saved={value} save={save} />
            </PopoverContent>
        </Popover>
    );
}

const titles: Record<DatePart, string> = {
    year: 'Choose a year',
    month: 'Choose a month, or save',
    day: 'Choose a day, or save',
};

const thisYear = new Date().getFullYear();

function Picker({
    draft,
    setDraft,
    open,
    saved,
    save,
}: {
    draft: PartialDateDraft;
    setDraft: (draft: PartialDateDraft) => void;
    open: boolean;
    /** The Partial Date saved, which Save is pointless for */
    saved: PartialDate | null;
    save: () => void;
}) {
    const { year, month, day } = draft.parts;
    const level = draftLevel(draft);
    const value = draftValue(draft);
    // After the year is removed, the years open where it was
    const near = lastYear(draft) ?? thisYear;
    return (
        <KeepsFocus.Provider value={open}>
            <PopoverTitle className="text-xs text-muted-foreground">{titles[level]}</PopoverTitle>
            <p className="sr-only" aria-live="polite">
                {value ? partialDateName(value) : 'No date'}
            </p>
            {/* The date so far, as en-GB writes it; each part removes itself and anything finer */}
            <div className="mt-1 mb-3 flex h-12 items-center gap-1 overflow-hidden border-b pb-2 text-lg font-semibold">
                {year === undefined && <span className="px-1.5 font-normal text-popover-foreground">No date yet</span>}
                {day !== undefined && (
                    <TrailPart label={`Remove day ${day}`} onClick={() => setDraft(remove(draft, 'day'))}>
                        {day}
                    </TrailPart>
                )}
                {month !== undefined && (
                    <TrailPart label={`Remove ${monthName(month)}`} onClick={() => setDraft(remove(draft, 'month'))}>
                        {monthName(month)}
                    </TrailPart>
                )}
                {year !== undefined && (
                    <TrailPart label={`Remove ${year}`} onClick={() => setDraft(remove(draft, 'year'))}>
                        {year}
                    </TrailPart>
                )}
            </div>
            <div className="h-64">
                {year === undefined ? (
                    <YearGrid near={near} onPick={n => setDraft(choose(draft, 'year', n))} />
                ) : month === undefined ? (
                    <MonthGrid key="months" onPick={n => setDraft(choose(draft, 'month', n))} />
                ) : (
                    <DayGrid year={year} month={month} selected={day} onPick={n => setDraft(choose(draft, 'day', n))} />
                )}
            </div>
            <div className="mt-3 flex items-center gap-2 border-t pt-3">
                {/* Focusable when disabled, so focus stays put when they have nothing left to do */}
                <Button
                    variant="ghost"
                    focusableWhenDisabled
                    disabled={value === null}
                    onClick={() => setDraft(clear(draft))}
                >
                    Clear
                </Button>
                <Button
                    variant="ghost"
                    className="ml-auto"
                    focusableWhenDisabled
                    disabled={draft.history.length === 0}
                    onClick={() => setDraft(undo(draft))}
                >
                    <Undo2Icon aria-hidden="true" /> Undo
                </Button>
                <Button focusableWhenDisabled disabled={value === saved} onClick={save}>
                    Save
                </Button>
            </div>
        </KeepsFocus.Provider>
    );
}

function TrailPart({ label, onClick, children }: { label: string; onClick: () => void; children: React.ReactNode }) {
    return (
        <button
            type="button"
            aria-label={label}
            onClick={onClick}
            className={cn(
                touchTarget,
                'justify-center rounded px-1.5 py-0.5 tabular-nums outline-none hover:bg-muted hover:line-through focus-visible:ring-2 focus-visible:ring-ring',
            )}
        >
            {children}
        </button>
    );
}

/** The cell a grid lets Tab reach. */
const activeCell = (popup: HTMLElement | null) =>
    popup?.querySelector<HTMLElement>('[data-cell][tabindex="0"]') ?? null;

/** Whether the picker is open, and so whether a grid takes back focus that the picker lost. */
const KeepsFocus = createContext(false);

/**
 * A picked cell, trail part or decade heading goes when it is used, losing focus. Then the grid takes it, rather
 * than the page, after every render; never while closing, when focus goes back to the trigger.
 */
function useKeepFocus(grid: React.RefObject<HTMLDivElement | null>) {
    const open = useContext(KeepsFocus);
    useEffect(() => {
        const popup = grid.current?.closest('[role="dialog"]');
        if (open && popup && !popup.contains(document.activeElement)) activeCell(grid.current)?.focus();
    });
}

type Cell = {
    key: number;
    text: string;
    label?: string;
    selected?: boolean;
    /** This year, decade or day, marked in teal */
    current?: boolean;
    /** A year or decade either side of the page, to fill the grid */
    outside?: boolean;
    /** Outside the years a Partial Date can have */
    disabled?: boolean;
    onClick: () => void;
};

/**
 * Cells in a fixed grid, one Tab stop: Home and End move to the first and last enabled cells.
 * The selected cell takes the Tab stop, else the current one, else the first enabled cell.
 */
function CellGrid({
    label,
    columns,
    cells,
    className,
    before,
}: {
    label: string;
    columns: number;
    cells: Array<Cell>;
    className: string;
    before?: React.ReactNode;
}) {
    const firstEnabled = cells.findIndex(cell => !cell.disabled);
    const lastEnabled = cells.findLastIndex(cell => !cell.disabled);
    const [active, setActive] = useState(
        () =>
            [
                cells.findIndex(cell => cell.selected && !cell.disabled),
                cells.findIndex(cell => cell.current && !cell.disabled),
            ].find(i => i >= 0) ?? firstEnabled,
    );
    const tabStop = cells[active] && !cells[active].disabled ? active : firstEnabled;
    const grid = useRef<HTMLDivElement>(null);
    useKeepFocus(grid);
    const moves: Record<string, number> = {
        ArrowLeft: -1,
        ArrowRight: 1,
        ArrowUp: -columns,
        ArrowDown: columns,
    };
    return (
        // biome-ignore lint/a11y/useSemanticElements: a fieldset would bring a border and legend for no gain
        <div
            ref={grid}
            role="group"
            aria-label={label}
            className={cn('grid h-full gap-1', className)}
            onKeyDown={event => {
                const buttons = [...event.currentTarget.querySelectorAll<HTMLElement>('[data-cell]')];
                const from = buttons.indexOf(event.target as HTMLElement);
                if (from < 0) return;
                const to =
                    event.key === 'Home'
                        ? firstEnabled
                        : event.key === 'End'
                          ? lastEnabled
                          : event.key in moves
                            ? from + moves[event.key]
                            : undefined;
                if (to === undefined || firstEnabled === -1) return;
                event.preventDefault();
                buttons[Math.min(Math.max(to, 0), buttons.length - 1)].focus();
            }}
        >
            {before}
            {cells.map((cell, i) => (
                <button
                    key={cell.key}
                    type="button"
                    data-cell
                    tabIndex={i === tabStop ? 0 : -1}
                    aria-label={cell.label}
                    aria-pressed={cell.selected ?? false}
                    disabled={cell.disabled}
                    onFocus={() => setActive(i)}
                    onClick={cell.onClick}
                    className={cn(
                        'min-h-0 rounded-md text-sm tabular-nums outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-30',
                        cell.outside && 'text-muted-foreground',
                        cell.current && 'font-semibold text-primary',
                        cell.selected && 'bg-primary text-primary-foreground hover:bg-primary',
                    )}
                >
                    {cell.text}
                </button>
            ))}
        </div>
    );
}

const decadeOf = (year: number) => Math.floor(year / 10) * 10;

/** A page of years is a decade, stepped a decade at a time; a page of decades a century, stepped a century. */
const zooms = {
    years: { unit: 1, page: 10, earlier: 'Earlier decade', later: 'Later decade' },
    decades: { unit: 10, page: 100, earlier: 'Earlier century', later: 'Later century' },
} as const;

/** Years a decade at a time; the heading zooms out to decades, a century at a time, and picking one zooms back. */
function YearGrid({ near, onPick }: { near: number; onPick: (year: number) => void }) {
    const [zoom, setZoom] = useState<keyof typeof zooms>('years');
    const [decade, setDecade] = useState(decadeOf(near));
    const { unit, page, earlier, later } = zooms[zoom];
    const start = Math.floor(decade / page) * page;
    // A unit either side of the page fills the 4 x 3 grid
    const cells: Array<Cell> = Array.from({ length: 12 }, (_, i) => start - unit + i * unit).map(n => ({
        key: n,
        text: zoom === 'years' ? String(n) : `${n}s`,
        current: n === (zoom === 'years' ? thisYear : decadeOf(thisYear)),
        outside: n < start || n >= start + page,
        selected: zoom === 'decades' && n === decadeOf(near),
        disabled: n + unit - 1 < earliestYear || n > latestYear,
        onClick: () => {
            if (zoom === 'years') return onPick(n);
            setDecade(n);
            setZoom('years');
        },
    }));
    const step = (by: number) => setDecade(start + by * page);
    return (
        <div className="flex h-full flex-col gap-1">
            <div className="flex items-center justify-between">
                <Button
                    variant="ghost"
                    onClick={() => step(-1)}
                    disabled={start - 1 < earliestYear}
                    aria-label={earlier}
                >
                    <ChevronLeftIcon aria-hidden="true" />
                </Button>
                {zoom === 'years' ? (
                    <Button
                        variant="ghost"
                        onClick={() => setZoom('decades')}
                        aria-label={`${start}s, choose a decade`}
                    >
                        {start}s
                    </Button>
                ) : (
                    <span className="text-sm font-medium tabular-nums">
                        {start} to {start + 99}
                    </span>
                )}
                <Button variant="ghost" onClick={() => step(1)} disabled={start + page > latestYear} aria-label={later}>
                    <ChevronRightIcon aria-hidden="true" />
                </Button>
            </div>
            <CellGrid
                // A new grid, and Tab stop, on every page
                key={`${zoom}-${start}`}
                label={zoom === 'years' ? `Years in the ${start}s` : `Decades from ${start} to ${start + 99}`}
                columns={4}
                cells={cells}
                className="min-h-0 flex-1 grid-cols-4 grid-rows-3"
            />
        </div>
    );
}

function MonthGrid({ onPick }: { onPick: (month: number) => void }) {
    const cells = Array.from({ length: 12 }, (_, i) => i + 1).map(month => ({
        key: month,
        text: monthName(month, 'short'),
        label: monthName(month),
        onClick: () => onPick(month),
    }));
    return <CellGrid label="Months" columns={3} cells={cells} className="grid-cols-3 grid-rows-4" />;
}

const weekdays = ['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'];

function DayGrid({
    year,
    month,
    selected,
    onPick,
}: {
    year: number;
    month: number;
    selected?: number;
    onPick: (day: number) => void;
}) {
    const offset = firstWeekday(year, month);
    const cells = Array.from({ length: daysIn(year, month) }, (_, i) => i + 1).map(day => ({
        key: day,
        text: String(day),
        label: `${day} ${monthName(month)} ${year}`,
        selected: day === selected,
        onClick: () => onPick(day),
    }));
    return (
        // Always six weeks of rows, so every month is the same height
        <CellGrid
            key={`${year}-${month}`}
            label={`Days in ${monthName(month)} ${year}`}
            columns={7}
            cells={cells}
            className="grid-cols-7 grid-rows-[auto_repeat(6,minmax(0,1fr))] gap-0.5"
            before={
                <>
                    {weekdays.map(weekday => (
                        <span
                            key={weekday}
                            aria-hidden="true"
                            className="grid h-6 place-items-center text-xs text-muted-foreground"
                        >
                            {weekday}
                        </span>
                    ))}
                    {offset > 0 && <span style={{ gridColumn: `span ${offset}` }} />}
                </>
            }
        />
    );
}
