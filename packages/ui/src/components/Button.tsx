import type { ButtonHTMLAttributes } from 'react';

export type ButtonVariant = 'default' | 'spot';

/** The class list for a Koma button, for links and router components that render their own element. */
export function buttonClass(variant: ButtonVariant = 'default', className = ''): string {
    return ['k-button', variant === 'spot' && 'k-button--spot', className].filter(Boolean).join(' ');
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: ButtonVariant };

export function Button({ variant = 'default', className = '', type = 'button', ...rest }: ButtonProps) {
    return <button type={type} className={buttonClass(variant, className)} {...rest} />;
}
