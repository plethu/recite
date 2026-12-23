# Written by `recite schema bindings`. Change the schema, not this file.
class_name DialogueCalls
extends RefCounted

enum Mood {
	ANGRY = -1257591042,
	CALM = -1292795114,
}

const MOOD_NAMES := {
	Mood.ANGRY: "angry",
	Mood.CALM: "calm",
}


class Speakers:
	extends RefCounted
	const FERRY_MAN := "ferry-man"


class GiveItemEffect:
	extends RefCounted
	const EFFECT := "give_item"
	const PARAMETERS := {
		"item": TYPE_STRING,
		"count": TYPE_INT,
	}
	var item: String
	var count: int


class RingEffect:
	extends RefCounted
	const EFFECT := "ring"
	const PARAMETERS := {
		"loud": TYPE_BOOL,
		"pitch": TYPE_FLOAT,
	}
	var loud: bool
	var pitch: float


class FeelsCondition:
	extends RefCounted
	const CONDITION := "feels"
	const RETURNS := TYPE_BOOL
	const PARAMETERS := {
		"mood": MOOD_NAMES,
	}
	var mood: Mood


class MoodOfCondition:
	extends RefCounted
	const CONDITION := "mood_of"
	const RETURNS := MOOD_NAMES
	const PARAMETERS := {
		"who": TYPE_STRING,
	}
	var who: String
