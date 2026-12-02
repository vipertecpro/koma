import { useId } from 'react';
import type { InputHTMLAttributes, ReactNode, SelectHTMLAttributes, TextareaHTMLAttributes } from 'react';

type Common = { label: string; error?: string; hint?: ReactNode };

/** The label, hint and error around a control, with the ids that tie them to it for screen readers. */
function Field({
    label,
    error,
    hint,
    id,
    control,
}: Common & {
    id?: string;
    control: (props: { id: string; 'aria-invalid'?: true; 'aria-describedby'?: string }) => ReactNode;
}) {
    const generated = useId();
    const fieldId = id ?? generated;
    const describedBy = error ? `${fieldId}-error` : hint ? `${fieldId}-hint` : undefined;

    return (
        <div className="k-field">
            <label className="k-label" htmlFor={fieldId}>
                {label}
            </label>
            {control({ id: fieldId, 'aria-invalid': error ? true : undefined, 'aria-describedby': describedBy })}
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

export function TextField({
    label,
    error,
    hint,
    id,
    className,
    ...input
}: Common & InputHTMLAttributes<HTMLInputElement>) {
    return (
        <Field
            label={label}
            error={error}
            hint={hint}
            id={id}
            control={(wiring) => (
                <input className={['k-input', className].filter(Boolean).join(' ')} {...wiring} {...input} />
            )}
        />
    );
}

export function TextArea({ label, error, hint, id, ...input }: Common & TextareaHTMLAttributes<HTMLTextAreaElement>) {
    return (
        <Field
            label={label}
            error={error}
            hint={hint}
            id={id}
            control={(wiring) => <textarea className="k-textarea" {...wiring} {...input} />}
        />
    );
}

export function SelectField({
    label,
    error,
    hint,
    id,
    children,
    ...select
}: Common & SelectHTMLAttributes<HTMLSelectElement>) {
    return (
        <Field
            label={label}
            error={error}
            hint={hint}
            id={id}
            control={(wiring) => (
                <select className="k-select" {...wiring} {...select}>
                    {children}
                </select>
            )}
        />
    );
}
