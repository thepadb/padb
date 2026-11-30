import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxList,
} from '@/components/ui/combobox';
import { countries, flag } from '@/lib/country';

type Country = { value: string; label: string };

// `{ value, label }`, so Base UI submits the code and shows and filters on the name
const items: Array<Country> = countries.map(({ code, name }) => ({ value: code, label: name }));

/** Chooses a country by typing its name, with its flag beside it; the form gets its code, e.g. `GB`. */
export function CountryCombobox({ name }: { name?: string }) {
    return (
        <Combobox items={items} name={name}>
            <ComboboxInput placeholder="Search countries" />
            <ComboboxContent>
                <ComboboxEmpty>No country found.</ComboboxEmpty>
                <ComboboxList>
                    {(item: Country) => (
                        <ComboboxItem key={item.value} value={item}>
                            <span aria-hidden="true">{flag(item.value)}</span>
                            {item.label}
                        </ComboboxItem>
                    )}
                </ComboboxList>
            </ComboboxContent>
        </Combobox>
    );
}
