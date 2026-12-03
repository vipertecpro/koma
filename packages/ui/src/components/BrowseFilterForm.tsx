import type { FormEvent } from 'react';

import { buttonClass } from './Button';

type Option = { value: string; label: string };
type Chosen = { format: string; origin: string; genre: string };

/**
 * Browse's filters: type, origin and genre, each a group of radio buttons drawn as chips, applied
 * together. The page decides where "Show results" goes; "Clear" applies nothing chosen.
 */
export function BrowseFilterForm({
    value,
    menu,
    onApply,
}: {
    value: { format: string | null; origin: string | null; genre: string | null };
    menu: { formats: Option[]; origins: Option[]; genres: string[] };
    onApply: (chosen: Chosen) => void;
}) {
    const submit = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        onApply({ format: text(form, 'format'), origin: text(form, 'origin'), genre: text(form, 'genre') });
    };

    return (
        <form action="/series" method="get" className="k-choices__form" onSubmit={submit}>
            <Choices legend="Type" name="format" value={value.format} options={menu.formats} />
            <Choices legend="Origin" name="origin" value={value.origin} options={menu.origins} />
            <Choices
                legend="Genre"
                name="genre"
                value={value.genre}
                options={menu.genres.map((genre) => ({ value: genre, label: genre }))}
            />
            <div className="k-choices__actions">
                <button
                    type="button"
                    className={buttonClass('ghost')}
                    onClick={() => onApply({ format: '', origin: '', genre: '' })}
                >
                    Clear
                </button>
                <button type="submit" className={buttonClass('primary')}>
                    Show results
                </button>
            </div>
        </form>
    );
}

function Choices({
    legend,
    name,
    value,
    options,
}: {
    legend: string;
    name: string;
    value: string | null;
    options: Option[];
}) {
    return (
        <fieldset className="k-choices">
            <legend>{legend}</legend>
            <div className="k-choices__list">
                {[{ value: '', label: 'Any' }, ...options].map((option) => (
                    <label key={option.value} className="k-chip">
                        <input
                            type="radio"
                            name={name}
                            value={option.value}
                            defaultChecked={(value ?? '') === option.value}
                        />
                        {option.label}
                    </label>
                ))}
            </div>
        </fieldset>
    );
}

function text(form: FormData, name: string): string {
    const value = form.get(name);
    return typeof value === 'string' ? value : '';
}
