// Written by `recite schema bindings`. Change the schema, not this file.

import { bindCondition, bindEffect } from "@plethu/recite-runtime";
import type { EffectHandler, Handlers } from "@plethu/recite-runtime";

export const Mood = {
  calm: "calm",
  wideAwake: "wide_awake",
} as const;
export type Mood = (typeof Mood)[keyof typeof Mood];

export const KeyKind = {
  gold: "金",
  silver: "銀",
} as const;
export type KeyKind = (typeof KeyKind)[keyof typeof KeyKind];

export const Speakers = {
  ferryMan: "ferry-man",
} as const;

export interface FeelsCondition {
  mood: Mood;
}

export interface MoodOfCondition {
  who: string;
}

export interface GiveItemEffect {
  item: string;
  howMany: number;
}

export interface RingEffect {
  loud: boolean;
  pitch: number;
}

export interface OpenEffect {
  key: KeyKind;
}

export interface ConditionHandlers {
  atSea: () => boolean;
  feels: (call: FeelsCondition) => boolean;
  moodOf: (call: MoodOfCondition) => Mood;
}

export interface EffectHandlers {
  fadeOut: EffectHandler;
  giveItem: EffectHandler<GiveItemEffect>;
  ring: EffectHandler<RingEffect>;
  open: EffectHandler<OpenEffect>;
}

export interface DialogueHandlers {
  conditions: ConditionHandlers;
  effects: EffectHandlers;
}

export function dialogueHandlers(handlers: DialogueHandlers): Handlers {
  return {
    conditions: [
      bindCondition({
        name: "at_sea",
        count: 0,
        read: () => undefined,
        handler: handlers.conditions.atSea,
        owner: handlers.conditions,
      }),
      bindCondition({
        name: "feels",
        count: 1,
        read: (args) => ({
          mood: args.oneOf(0, Mood),
        }),
        handler: handlers.conditions.feels,
        owner: handlers.conditions,
      }),
      bindCondition({
        name: "mood_of",
        count: 1,
        read: (args) => ({
          who: args.string(0),
        }),
        handler: handlers.conditions.moodOf,
        owner: handlers.conditions,
      }),
    ],
    effects: [
      bindEffect({
        name: "fade_out",
        count: 0,
        read: () => undefined,
        handler: handlers.effects.fadeOut,
        owner: handlers.effects,
      }),
      bindEffect({
        name: "give_item",
        count: 2,
        read: (args) => ({
          item: args.string(0),
          howMany: args.int(1),
        }),
        handler: handlers.effects.giveItem,
        owner: handlers.effects,
      }),
      bindEffect({
        name: "ring",
        count: 2,
        read: (args) => ({
          loud: args.bool(0),
          pitch: args.float(1),
        }),
        handler: handlers.effects.ring,
        owner: handlers.effects,
      }),
      bindEffect({
        name: "開ける",
        count: 1,
        read: (args) => ({
          key: args.oneOf(0, KeyKind),
        }),
        handler: handlers.effects.open,
        owner: handlers.effects,
      }),
    ],
  };
}
