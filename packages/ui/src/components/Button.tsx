import type { ButtonHTMLAttributes } from 'react';

/**
 * `primary` is the one action a view exists for, so use it once per view. `secondary` is
 * everything else, `ghost` sits in toolbars and `danger` only confirms something destructive.
 */
export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';
export type ButtonSize = 'sm' | 'md' | 'lg';

/** The class list for a Koma button, for links and router components that render their own element. */
export function buttonClass(variant: ButtonVariant = 'secondary', className = '', size: ButtonSize = 'md'): string {
    return [
        'k-button',
        variant !== 'secondary' && `k-button--${variant}`,
        size !== 'md' && `k-button--${size}`,
        className,
    ]
        .filter(Boolean)
        .join(' ');
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: ButtonVariant; size?: ButtonSize };

export function Button({ variant = 'secondary', size = 'md', className = '', type = 'button', ...rest }: ButtonProps) {
    return <button type={type} className={buttonClass(variant, className, size)} {...rest} />;
}
