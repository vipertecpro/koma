import { useId } from 'react';
import type { InputHTMLAttributes, ReactNode, TextareaHTMLAttributes } from 'react';

type Common = { label: string; error?: string; hint?: ReactNode };

/** A labelled input with its hint and error wired to the input for screen readers. */
export function TextField({ label, error, hint, id, ...input }: Common & InputHTMLAttributes<HTMLInputElement>) {
    const generated = useId();
    const fieldId = id ?? generated;

    return (
        <div className="k-field">
            <label className="k-label" htmlFor={fieldId}>
                {label}
            </label>
            <input
                id={fieldId}
                className="k-input"
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? `${fieldId}-error` : hint ? `${fieldId}-hint` : undefined}
                {...input}
            />
            {hint && !error ? (
                <span id={`${fieldId}-hint`} className="k-hint">
                    {hint}
                </span>
            ) : null}
            {error ? (
                <span id={`${fieldId}-error`} className="k-error" role="alert">
                    {error}
                </span>
            ) : null}
        </div>
    );
}

export function TextArea({ label, error, hint, id, ...input }: Common & TextareaHTMLAttributes<HTMLTextAreaElement>) {
    const generated = useId();
    const fieldId = id ?? generated;

    return (
        <div className="k-field">
            <label className="k-label" htmlFor={fieldId}>
                {label}
            </label>
            <textarea
                id={fieldId}
                className="k-textarea"
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? `${fieldId}-error` : hint ? `${fieldId}-hint` : undefined}
                {...input}
            />
            {hint && !error ? (
                <span id={`${fieldId}-hint`} className="k-hint">
                    {hint}
                </span>
            ) : null}
            {error ? (
                <span id={`${fieldId}-error`} className="k-error" role="alert">
                    {error}
                </span>
            ) : null}
        </div>
    );
}
