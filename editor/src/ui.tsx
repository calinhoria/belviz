import { clsx, type ClassValue } from "clsx";
import { DropdownMenu, Popover, Slider as RadixSlider, Switch as RadixSwitch } from "radix-ui";
import type { ComponentProps, ReactNode } from "react";
import { twMerge } from "tailwind-merge";

export const cn = (...classes: ClassValue[]) => twMerge(clsx(classes));

export function Button({ className, variant = "plain", ...props }: ComponentProps<"button"> & { variant?: "plain" | "solid" | "quiet" }) {
  return (
    <button
      type="button"
      className={cn(
        "inline-flex h-7 shrink-0 items-center justify-center gap-1.5 rounded-md px-2.5 text-sm transition-colors disabled:pointer-events-none disabled:opacity-40",
        variant === "plain" && "border border-line bg-raised hover:bg-[#303034]",
        variant === "solid" && "bg-ink font-medium text-black hover:bg-white",
        variant === "quiet" && "text-soft hover:bg-raised hover:text-ink data-[state=open]:bg-raised",
        className,
      )}
      {...props}
    />
  );
}
/** `label` is read aloud and shown as a tooltip. */
export function IconButton({ label, className, active, ...props }: ComponentProps<"button"> & { label: string; active?: boolean }) {
  return (
    <Button
      variant="quiet"
      aria-label={label}
      title={label}
      className={cn("w-7 px-0 [&_svg]:size-4", active && "bg-raised text-ink", className)}
      {...props}
    />
  );
}
export const inputClass =
  "h-7 w-full min-w-0 rounded-md border border-line bg-field px-2 text-sm text-ink placeholder:text-[#77777f] aria-invalid:border-danger";

export function Slider({ label, ...props }: ComponentProps<typeof RadixSlider.Root> & { label: string }) {
  return (
    <RadixSlider.Root className="relative flex h-7 min-w-0 flex-1 touch-none items-center" {...props}>
      <RadixSlider.Track className="relative h-[3px] grow rounded-full bg-[#3a3a3f]">
        <RadixSlider.Range className="absolute h-full rounded-full bg-[#8a8a92]" />
      </RadixSlider.Track>
      <RadixSlider.Thumb aria-label={label} className="block size-3 rounded-full bg-ink shadow-sm" />
    </RadixSlider.Root>
  );
}
export function Switch(props: ComponentProps<typeof RadixSwitch.Root>) {
  return (
    <RadixSwitch.Root
      className="h-4 w-7 shrink-0 rounded-full bg-[#46464c] p-0.5 transition-colors data-[state=checked]:bg-accent"
      {...props}
    >
      <RadixSwitch.Thumb className="block size-3 rounded-full bg-white transition-transform data-[state=checked]:translate-x-3" />
    </RadixSwitch.Root>
  );
}

const floating = "z-50 rounded-lg border border-line bg-raised p-1 shadow-xl shadow-black/50";
export function Menu({ trigger, children, align = "start" }: { trigger: ReactNode; children: ReactNode; align?: "start" | "end" }) {
  return (
    <DropdownMenu.Root modal={false}>
      <DropdownMenu.Trigger asChild>{trigger}</DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align={align} sideOffset={4} collisionPadding={8} className={cn(floating, "min-w-44")}>
          {children}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
export function MenuItem({ children, hint, ...props }: ComponentProps<typeof DropdownMenu.Item> & { hint?: string }) {
  return (
    <DropdownMenu.Item
      className="flex h-7 items-center gap-2 rounded-md px-2 text-sm outline-none data-[disabled]:opacity-40 data-[highlighted]:bg-[#37373c] [&_svg]:size-4 [&_svg]:text-soft"
      {...props}
    >
      {children}
      {hint && <span className="ml-auto pl-4 text-soft">{hint}</span>}
    </DropdownMenu.Item>
  );
}
export const MenuLabel = ({ children }: { children: ReactNode }) => (
  <DropdownMenu.Label className="px-2 pt-2 pb-1 text-xs text-soft">{children}</DropdownMenu.Label>
);
export const MenuLine = () => <DropdownMenu.Separator className="mx-1 my-1 h-px bg-line" />;

export function Pop({ trigger, children }: { trigger: ReactNode; children: ReactNode }) {
  return (
    <Popover.Root>
      <Popover.Trigger asChild>{trigger}</Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="end" sideOffset={4} collisionPadding={8} className={cn(floating, "p-3")}>
          {children}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
