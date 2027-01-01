# Companion Play and management

Manage > Companion remains the authoring and setup surface. Its overview, creature stat block,
custom traits, adjustments, resource editors and notes use the same companion snapshot as Play.

Play > Companions is present only when a character has companions. Select one companion to
see health, temporary HP, individual conditions, resource balances, checks, saves, skills,
initiative, actions, bonus actions, reactions, traits, defenses, movement and senses.
The existing roll provider records companion names in history. Imported action prose offers
attack and damage buttons only when an explicit recognized modifier or dice expression appears.
Unrecognized prose remains readable; no attack values are invented.

Session state is saved under each companion's edits, with backward-compatible defaults.
Damage taken is stored separately from derived maximum HP. Temporary HP absorbs damage first.
Companion rest buttons recover only that companion: a short rest replenishes short-rest pools;
a long rest clears damage and temporary HP and replenishes short- and long-rest pools.
Manual pools and conditions are not silently reset. These rests are independent of the owner's
rest, because not every companion or summon rests with its owner. Changing an added companion's
creature resets session damage, conditions and spent resources, preserving its authored pools.

Resource definitions are manually configured per companion in Manage: label, maximum uses and
recovery setting. They are not automatically granted by class content yet. Formula-only HP
needs a numeric creature maximum before it can be damaged or healed. Conditions are manual
tracking, not an automatic modifiers engine. The existing custom-trait mechanical effects
continue to determine companion stats.
