"""Normalize a deliberately small supported subset of archived build 4944 data.

No simulator code is imported. Effect implementations below are project-authored.
Input archives and their hashes are retained for audit, not loaded at game runtime.
"""
from pathlib import Path
import hashlib
import json
import sys

ROOT = Path(__file__).resolve().parents[1]
CHECK = '--check' in sys.argv[1:]
source = ROOT / 'content/sources'
en = {c['id']: c for c in json.loads((source/'4944.enUS.cards.json').read_text(encoding='utf-8'))}
zh = {c['id']: c for c in json.loads((source/'4944.zhCN.cards.json').read_text(encoding='utf-8'))}
ids = ['CS2_231','CS2_168','CS1_042','CS2_171','CS2_172','CS2_120','CS2_125',
       'CS2_124','CS2_182','CS2_179','CS2_200','CS2_189','EX1_011','CS2_029',
       'CS2_023','CS2_106','EX1_606','GAME_005','CS2_034','CS2_102']
effects = {
    'EX1_558': [{'op':'DestroyOpposingWeaponAndDraw'}],
    'EX1_066': [{'op':'DestroyOpposingWeapon'}],
    'EX1_593': [{'op':'Damage','amount':3,'target':'OpposingHero'}],
    'EX1_283': [{'op':'Freeze','target':'Chosen'}],
    'NEW1_041': [{'op':'DestroyRandomEnemyMinion','max_attack':2}],
    'EX1_284': [{'op':'Draw','count':1}],
    'CS2_203': [{'op':'Silence'}],
    'EX1_048': [{'op':'Silence'}],
    'CS2_189': [{'op':'Damage','amount':1,'target':'Chosen'}],
    'EX1_011': [{'op':'Heal','amount':2,'target':'Chosen'}],
    'CS2_029': [{'op':'Damage','amount':6,'target':'Chosen'}],
    'CS2_023': [{'op':'Draw','count':2}],
    'EX1_606': [{'op':'Armor','amount':5},{'op':'Draw','count':1}],
    'GAME_005': [{'op':'TemporaryMana','amount':1}],
    'CS2_022': [{'op':'Transform','into':'CS2_tk1'}],
    'CS2_034': [{'op':'Damage','amount':1,'target':'Chosen'}],
    'CS2_102': [{'op':'Armor','amount':2}],
    'EX1_015': [{'op':'Draw','count':1}],
    'CS2_147': [{'op':'Draw','count':1}],
    'CS2_150': [{'op':'Damage','amount':2,'target':'Chosen'}],
    'CS2_141': [{'op':'Damage','amount':1,'target':'Chosen'}],
    'CS2_117': [{'op':'Heal','amount':3,'target':'Chosen'}],
    'EX1_583': [{'op':'Heal','amount':4,'target':'ActingHero'}],
    'CS2_025': [{'op':'DamageMinions','amount':1,'scope':'Enemy'}],
    'CS2_032': [{'op':'DamageMinions','amount':4,'scope':'Enemy'}],
    'EX1_400': [{'op':'DamageMinions','amount':1,'scope':'All'}],
    'CS2_024': [{'op':'Damage','amount':3,'target':'Chosen'},{'op':'Freeze','target':'Chosen'}],
    'CS2_026': [{'op':'FreezeMinions','scope':'Enemy'}],
    'CS2_028': [{'op':'DamageMinions','amount':2,'scope':'Enemy'},{'op':'FreezeMinions','scope':'Enemy'}],
}
deathrattles = {
    'EX1_029': [{'op':'Damage','amount':2,'target':'OpposingHero'}],
    'EX1_096': [{'op':'Draw','count':1}],
    'EX1_556': [{'op':'SummonToken','card':'skele21','count':1}],
    'EX1_110': [{'op':'SummonToken','card':'EX1_110t','count':1}],
    'EX1_016': [{'op':'TakeControl'}],
}
def generate(release_id, card_ids, ruleset='classic-slice-rules-v1', status='partial-support'):
    cards = []
    for id in card_ids:
        raw = en[id]
        unknown = set(raw.get('mechanics', [])) - {'TAUNT','CHARGE','BATTLECRY','DIVINE_SHIELD','FREEZE','WINDFURY','STEALTH','POISONOUS','DEATHRATTLE'}
        assert not unknown, (id, unknown)
        assert 'BATTLECRY' not in raw.get('mechanics',[]) or id in effects, ('Missing battlecry',id)
        assert 'FREEZE' not in raw.get('mechanics',[]) or id in effects, ('Missing freeze behavior',id)
        assert raw['type'] not in {'SPELL','HERO_POWER'} or id in effects, ('Missing spell/power effect',id)
        cards.append(dict(id=id, revision='4944-r1', name=zh[id]['name'],
            **{'class':raw.get('playerClass','NEUTRAL').title()},
            kind={'MINION':'Minion','SPELL':'Spell','WEAPON':'Weapon','HERO_POWER':'HeroPower'}[raw['type']],
            cost=raw.get('cost',0), attack=raw.get('attack',0), health=raw.get('health',0),
            durability=raw.get('durability',0), collectible=raw.get('collectible',False),
            keywords=[('DivineShield' if k == 'DIVINE_SHIELD' else k.title()) for k in raw.get('mechanics',[]) if k not in {'BATTLECRY','FREEZE','DEATHRATTLE'}],
            effects=effects.get(id,[])))
        deathrattle = deathrattles.get(id, [])
        assert ('DEATHRATTLE' in raw.get('mechanics', [])) == bool(deathrattle), ('deathrattle mismatch', id)
        if deathrattle:
            cards[-1]['deathrattle'] = deathrattle
        if id in {'CS2_203','EX1_048'}:
            assert {'REQ_MINION_TARGET','REQ_TARGET_IF_AVAILABLE'} <= set(raw['playRequirements']), (id,raw['playRequirements'])
            cards[-1]['targeting'] = {'kind':'Minion','requirement':'IfAvailable'}
        if id == 'CS2_022':
            assert {'REQ_TARGET_TO_PLAY','REQ_MINION_TARGET'} <= set(raw['playRequirements'])
            cards[-1]['targeting'] = {'kind':'Minion','requirement':'Required'}
        if id == 'EX1_283':
            assert 'REQ_TARGET_IF_AVAILABLE' in raw['playRequirements']
            cards[-1]['targeting'] = {'kind':'Character','requirement':'IfAvailable'}
        if id in {'CS2_142','EX1_582','CS2_197','CS2_155','EX1_284','EX1_563'}:
            assert raw['spellDamage'] == (5 if id == 'EX1_563' else 1)
            cards[-1]['spell_damage'] = raw['spellDamage']
        else:
            assert not raw.get('spellDamage',0), ('Unmapped spell damage',id)
        if id in {'EX1_066','EX1_029','EX1_096','EX1_556','skele21','CS2_tk1'}:
            assert raw['rarity'] == 'COMMON'
            cards[-1]['rarity'] = 'Common'
        if raw.get('rarity') == 'LEGENDARY':
            cards[-1]['rarity'] = 'Legendary'
    manifest = dict(release_id=release_id, historical_patch='1.0.0.4944',
        date='2014-03-11', ruleset_id=ruleset, rng_version='splitmix64-v1',
        status=status, sources=[
            'https://hearthstone.blizzard.com/en-us/news/13154924',
            'https://api.hearthstonejson.com/v1/4944/enUS/cards.json',
            'https://api.hearthstonejson.com/v1/4944/zhCN/cards.json'], card_ids=card_ids)
    if ruleset in {'classic-slice-rules-v12', 'classic-slice-rules-v13'}:
        manifest['sources'].append('https://github.com/jleclanche/fireplace/blob/a2cc6bcbc9ca7a5c889fc0c6f676e41568beab8c/fireplace/deck.py')
    for rel, obj in [(f'content/cards/{release_id}.json',cards),
                     (f'content/releases/{release_id}.json',manifest)]:
        path = ROOT / rel
        text = json.dumps(obj,ensure_ascii=False,indent=2)+'\n'
        if CHECK:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {rel}'
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text,encoding='utf-8')
generate('classic-4944-slice-v1',ids)
extra=['EX1_015','CS2_147','CS2_213','CS2_187','EX1_405','CS2_162','CS2_131',
       'CS2_186','CS2_118','CS2_201','CS2_121','CS2_127']
generate('classic-4944-expanded-v1',ids+extra)
second=['CS2_119','CS1_069','CS2_150','CS2_141','CS2_117','EX1_583','CS2_173']
generate('classic-4944-expanded-v2',ids+extra+second)
generate('classic-4944-batch-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400'], 'classic-slice-rules-v2')
generate('classic-4944-shield-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400','EX1_008','EX1_020','EX1_023','EX1_032'], 'classic-slice-rules-v3')
generate('classic-4944-freeze-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400','EX1_008','EX1_020','EX1_023','EX1_032','CS2_024','CS2_026','CS2_028'], 'classic-slice-rules-v4', 'partial-support-experimental-freeze')
generate('classic-4944-silence-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400','EX1_008','EX1_020','EX1_023','EX1_032','CS2_024','CS2_026','CS2_028','CS2_203','EX1_048'], 'classic-slice-rules-v5', 'partial-support-experimental-freeze')
generate('classic-4944-windfury-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400','EX1_008','EX1_020','EX1_023','EX1_032','CS2_024','CS2_026','CS2_028','CS2_203','EX1_048','CS2_169','EX1_021','EX1_033'], 'classic-slice-rules-v6', 'partial-support-experimental-freeze')
generate('classic-4944-stealth-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400','EX1_008','EX1_020','EX1_023','EX1_032','CS2_024','CS2_026','CS2_028','CS2_203','EX1_048','CS2_169','EX1_021','EX1_033','EX1_010','EX1_017','EX1_028','CS2_161'], 'classic-slice-rules-v7', 'partial-support-experimental-freeze')
generate('classic-4944-spell-damage-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400','EX1_008','EX1_020','EX1_023','EX1_032','CS2_024','CS2_026','CS2_028','CS2_203','EX1_048','CS2_169','EX1_021','EX1_033','EX1_010','EX1_017','EX1_028','CS2_161','CS2_142','EX1_582','CS2_197','CS2_155','EX1_284'], 'classic-slice-rules-v8', 'partial-support-experimental-freeze')
generate('classic-4944-random-destroy-v1',ids+extra+second+['CS2_025','CS2_032','EX1_400','EX1_008','EX1_020','EX1_023','EX1_032','CS2_024','CS2_026','CS2_028','CS2_203','EX1_048','CS2_169','EX1_021','EX1_033','EX1_010','EX1_017','EX1_028','CS2_161','CS2_142','EX1_582','CS2_197','CS2_155','EX1_284','NEW1_041'], 'classic-slice-rules-v9', 'partial-support-experimental-freeze')
from build_tgt_content import generate_tgt
classic_battlecry_ids = json.loads((ROOT/'content/releases/classic-4944-random-destroy-v1.json').read_text(encoding='utf-8'))['card_ids']+['EX1_593','EX1_283']
generate('classic-4944-battlecry-v1',classic_battlecry_ids,'classic-slice-rules-v10','partial-support-experimental-freeze')

generate('classic-4944-poisonous-v1',classic_battlecry_ids+['EX1_170'],'classic-slice-rules-v11','partial-support-experimental-freeze')

generate('classic-4944-legendary-v1',classic_battlecry_ids+['EX1_170','EX1_563'],'classic-slice-rules-v12','partial-support-experimental-freeze')

generate('classic-4944-weapon-break-v1',classic_battlecry_ids+['EX1_170','EX1_563','EX1_066'],'classic-slice-rules-v13','partial-support-experimental-freeze')

generate('classic-4944-weapon-draw-v1',classic_battlecry_ids+['EX1_170','EX1_563','EX1_066','EX1_558'],'classic-slice-rules-v14','partial-support-experimental-freeze')

generate('classic-4944-deathrattle-v1',classic_battlecry_ids+['EX1_170','EX1_563','EX1_066','EX1_558','EX1_029','EX1_096'],'classic-slice-rules-v15','partial-support-experimental-freeze')

generate('classic-4944-summon-v1',classic_battlecry_ids+['EX1_170','EX1_563','EX1_066','EX1_558','EX1_029','EX1_096','EX1_556','skele21'],'classic-slice-rules-v16','partial-support-experimental-freeze')

generate('classic-4944-summon-v2',classic_battlecry_ids+['EX1_170','EX1_563','EX1_066','EX1_558','EX1_029','EX1_096','EX1_556','skele21','EX1_110','EX1_110t'],'classic-slice-rules-v16','partial-support-experimental-freeze')

generate('classic-4944-polymorph-v1',classic_battlecry_ids+['EX1_170','EX1_563','EX1_066','EX1_558','EX1_029','EX1_096','EX1_556','skele21','EX1_110','EX1_110t','CS2_022','CS2_tk1'],'classic-slice-rules-v17','partial-support-experimental-freeze')

generate('classic-4944-control-v1',classic_battlecry_ids+['EX1_170','EX1_563','EX1_066','EX1_558','EX1_029','EX1_096','EX1_556','skele21','EX1_110','EX1_110t','CS2_022','CS2_tk1','EX1_016'],'classic-slice-rules-v18','partial-support-experimental-freeze')
from build_gvg_content import generate_gvg
from build_naxx_content import generate_naxx
from build_brm_content import generate_brm
from build_tgt_expanded import generate_tgt_expanded
from build_tgt_battlecry import generate_tgt_battlecry
from build_poisonous_content import generate_tgt_poisonous
from build_legendary_content import generate_tgt_legendary
from build_weapon_break_content import generate_tgt_weapon_break
from build_weapon_draw_content import generate_tgt_weapon_draw
from build_deathrattle_content import generate_tgt_deathrattle
from build_summon_content import generate_tgt_summon
from build_summon2_content import generate_tgt_summon2
from build_aoe_content import generate_tgt_aoe
from build_weapon_deathrattle_content import generate_tgt_weapon_deathrattle
from build_polymorph_content import generate_tgt_polymorph
from build_random_summon_content import generate_tgt_random_summon
from build_random_summon2_content import generate_tgt_random_summon2
from build_drawback_content import generate_tgt_drawback
from build_control_content import generate_tgt_control
from build_pair_content import generate_tgt_pair
from build_resurrect_content import generate_tgt_resurrect
from build_class_minion_content import generate_class_minion
from build_rarity_fix_content import generate_rarity_fix
from build_equip_content import generate_equip
from audit_rarity import audit as audit_rarity
generate_tgt(ROOT, CHECK)
generate_gvg(ROOT, CHECK)
generate_naxx(ROOT, CHECK)
generate_brm(ROOT, CHECK)
generate_tgt_expanded(ROOT, CHECK)
generate_tgt_battlecry(ROOT, CHECK)

generate_tgt_poisonous(ROOT, CHECK)

generate_tgt_legendary(ROOT, CHECK)

generate_tgt_weapon_break(ROOT, CHECK)

generate_tgt_weapon_draw(ROOT, CHECK)

generate_tgt_deathrattle(ROOT, CHECK)

generate_tgt_summon(ROOT, CHECK)

generate_tgt_summon2(ROOT, CHECK)

generate_tgt_aoe(ROOT, CHECK)

generate_tgt_weapon_deathrattle(ROOT, CHECK)

generate_tgt_polymorph(ROOT, CHECK)

generate_tgt_random_summon(ROOT, CHECK)

generate_tgt_random_summon2(ROOT, CHECK)

generate_tgt_drawback(ROOT, CHECK)

generate_tgt_control(ROOT, CHECK)

generate_tgt_pair(ROOT, CHECK)

generate_tgt_resurrect(ROOT, CHECK)
generate_class_minion(ROOT, CHECK)
generate_rarity_fix(ROOT, CHECK)
generate_equip(ROOT, CHECK)
from build_classic_spells_content import generate_classic_spells
generate_classic_spells(ROOT, CHECK)
from build_mana_wyrm_content import generate_mana_wyrm
generate_mana_wyrm(ROOT, CHECK)
from build_cost_aura_content import generate_cost_aura
generate_cost_aura(ROOT, CHECK)
rarity_audit = audit_rarity(ROOT)
print(f'Rarity audit: {rarity_audit["compared"]} explicit definitions checked; '
      f'{len(rarity_audit["known_frozen_errors"])} published v1 errors retained, corrected in v2.')
hashes = {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted([*source.glob('*.cards.json'),*source.glob('*.CardDefs.xml')])}
if CHECK:
    assert json.loads((source/'SHA256.json').read_text(encoding='utf-8')) == hashes, 'Source archive hash mismatch'
else:
    (source/'SHA256.json').write_text(json.dumps(hashes,indent=2)+'\n',encoding='utf-8')
print(('Checked' if CHECK else 'Generated')+' immutable 4944 slice (20), expanded v1 (32), v2 (39), batch (42), shield (46), freeze (49), silence (51), windfury (54), stealth (58), spell damage (63) and random destroy (64) definitions.')

from build_water_elemental_content import generate_water_elemental
generate_water_elemental(ROOT, CHECK)

from build_finishers_content import generate_finishers
generate_finishers(ROOT, CHECK)

from build_cleave_content import generate_cleave
generate_cleave(ROOT, CHECK)

from build_battle_rage_content import generate_battle_rage
generate_battle_rage(ROOT, CHECK)

from build_damage_trigger_content import generate_damage_triggers
generate_damage_triggers(ROOT, CHECK)

from build_conditional_damage_content import generate_conditional_damage
generate_conditional_damage(ROOT, CHECK)

from build_slam_content import generate_slam
generate_slam(ROOT, CHECK)

from build_rage_buff_content import generate_rage_buff
generate_rage_buff(ROOT, CHECK)

from build_enrage_content import generate_enrage
generate_enrage(ROOT, CHECK)

from build_ice_lance_content import generate_ice_lance
generate_ice_lance(ROOT, CHECK)

from build_arcane_missiles_content import generate_arcane_missiles
generate_arcane_missiles(ROOT, CHECK)

from build_cone_of_cold_content import generate_cone_of_cold
generate_cone_of_cold(ROOT, CHECK)

from build_gorehowl_content import generate_gorehowl
generate_gorehowl(ROOT, CHECK)

from build_brawl_content import generate_brawl
generate_brawl(ROOT, CHECK)

from build_charge_spell_content import generate_charge_spell
generate_charge_spell(ROOT, CHECK)

from build_rampage_content import generate_rampage
generate_rampage(ROOT, CHECK)

from build_shattered_sun_content import generate_shattered_sun
generate_shattered_sun(ROOT, CHECK)

from build_thalnos_content import generate_thalnos
generate_thalnos(ROOT, CHECK)

from build_shield_bodies_content import generate_shield_bodies
generate_shield_bodies(ROOT, CHECK)

from build_alexstrasza_content import generate_alexstrasza
generate_alexstrasza(ROOT, CHECK)

from build_big_game_hunter_content import generate_big_game_hunter
generate_big_game_hunter(ROOT, CHECK)

from build_black_knight_content import generate_black_knight
generate_black_knight(ROOT, CHECK)

from build_raging_worgen_content import generate_raging_worgen
generate_raging_worgen(ROOT, CHECK)

from build_acolyte_content import generate_acolyte
generate_acolyte(ROOT, CHECK)

from build_gurubashi_content import generate_gurubashi
generate_gurubashi(ROOT, CHECK)

from build_enrage_bodies_content import generate_enrage_bodies
generate_enrage_bodies(ROOT, CHECK)

from build_group_heal_content import generate_group_heal
generate_group_heal(ROOT, CHECK)

from build_auctioneer_content import generate_auctioneer
generate_auctioneer(ROOT, CHECK)

from build_blademaster_content import generate_blademaster
generate_blademaster(ROOT, CHECK)

from build_self_damage_decks_content import generate_self_damage_decks
generate_self_damage_decks(ROOT, CHECK)

from build_battlecry_summon_content import generate_battlecry_summon
generate_battlecry_summon(ROOT, CHECK)

from build_battlecry_summon_bodies_content import generate_battlecry_summon_bodies
generate_battlecry_summon_bodies(ROOT, CHECK)

from build_frostwolf_content import generate_frostwolf
generate_frostwolf(ROOT, CHECK)

from build_bloodsail_raider_content import generate_bloodsail_raider
generate_bloodsail_raider(ROOT, CHECK)

from build_deckhand_content import generate_deckhand
generate_deckhand(ROOT, CHECK)

from build_corsair_content import generate_corsair
generate_corsair(ROOT, CHECK)

from build_dread_corsair_content import generate_dread_corsair
generate_dread_corsair(ROOT, CHECK)

from build_questing_content import generate_questing
generate_questing(ROOT, CHECK)

from build_control_charge_fix_content import generate_control_charge_fix
generate_control_charge_fix(ROOT, CHECK)

from build_giants_content import generate_giants

generate_giants(ROOT, CHECK)

from build_mountain_giant_content import generate_mountain_giant

generate_mountain_giant(ROOT, CHECK)

from build_adjacent_taunt_content import generate_adjacent_taunt

generate_adjacent_taunt(ROOT, CHECK)

from build_coldlight_content import generate_coldlight

generate_coldlight(ROOT, CHECK)

from build_warden_content import generate_warden

generate_warden(ROOT, CHECK)

from build_watcher_content import generate_watcher

generate_watcher(ROOT, CHECK)

from build_heroic_strike_content import generate_heroic_strike

generate_heroic_strike(ROOT, CHECK)

from build_upgrade_content import generate_upgrade

generate_upgrade(ROOT, CHECK)

from build_warsong_content import generate_warsong

generate_warsong(ROOT, CHECK)

from build_commanding_shout_content import generate_commanding_shout
generate_commanding_shout(ROOT, CHECK)

from build_antonidas_content import generate_antonidas
generate_antonidas(ROOT, CHECK)
from build_ice_barrier_content import generate_ice_barrier
generate_ice_barrier(ROOT, CHECK)

# Cumulative snapshots are immutable; generate each version only once.
# Fixed historical checks only. New batches use card_batch.py and their data manifest.
if CHECK:
    from build_classic_v44 import generate as check_classic_v44
    from build_classic_v45 import generate as check_classic_v45
    from build_classic_v46 import generate as check_classic_v46
    check_classic_v44(check=True)
    check_classic_v45(check=True)
    check_classic_v46(check=True)
    from build_classic_v47 import generate as check_classic_v47
    check_classic_v47(check=True)
