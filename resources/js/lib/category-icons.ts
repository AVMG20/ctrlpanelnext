import {
    Anchor,
    Axe,
    Bot,
    Boxes,
    Car,
    Castle,
    Crosshair,
    Crown,
    Dices,
    Fish,
    Flame,
    Gamepad2,
    Ghost,
    Globe,
    Joystick,
    Map as MapIcon,
    Mountain,
    PawPrint,
    Pickaxe,
    Puzzle,
    Rocket,
    Server,
    Shield,
    Ship,
    Skull,
    Sprout,
    Swords,
    Target,
    Tent,
    Tractor,
    Trees,
    Trophy,
    WandSparkles,
    Zap,
} from '@lucide/vue';
import type { Component } from 'vue';

/** The Lucide icons a category may use, by the kebab-case name stored in `categories.icon`. */
export const categoryIcons: Record<string, Component> = {
    'gamepad-2': Gamepad2,
    pickaxe: Pickaxe,
    axe: Axe,
    trees: Trees,
    'paw-print': PawPrint,
    swords: Swords,
    shield: Shield,
    castle: Castle,
    crosshair: Crosshair,
    target: Target,
    skull: Skull,
    ghost: Ghost,
    rocket: Rocket,
    car: Car,
    tractor: Tractor,
    ship: Ship,
    anchor: Anchor,
    fish: Fish,
    mountain: Mountain,
    sprout: Sprout,
    tent: Tent,
    map: MapIcon,
    globe: Globe,
    flame: Flame,
    zap: Zap,
    crown: Crown,
    trophy: Trophy,
    'wand-sparkles': WandSparkles,
    dices: Dices,
    puzzle: Puzzle,
    joystick: Joystick,
    bot: Bot,
    boxes: Boxes,
    server: Server,
};

export function categoryIcon(name: string | null | undefined): Component {
    return (name && categoryIcons[name]) || Gamepad2;
}

/** Whether a category's icon is a bundled image path, such as `/images/games/minecraft-icon.webp`, not a Lucide name. */
export function isIconImage(icon: string | null | undefined): icon is string {
    return icon?.startsWith('/') ?? false;
}
