package net.minecraft.world.item;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.tile.Tile;

public class WeaponItem extends Item {
    private int damage;

    public WeaponItem(int id, Item.Tier tier) {
        super(id);
        this.maxStackSize = 1;
        this.setMaxDamage(tier.getUses());
        this.damage = 4 + tier.getAttackDamageBonus() * 2;
    }

    public float getDestroySpeed(ItemInstance itemInstance, Tile tile) {
        return tile.id == Tile.web.id ? 15.0F : 1.5F;
    }

    public boolean hurtEnemy(ItemInstance itemInstance, Mob mob, Mob attacker) {
        itemInstance.hurt(1, attacker);
        return true;
    }

    public boolean mineBlock(ItemInstance itemInstance, int tile, int x, int y, int z, Mob attacker) {
        itemInstance.hurt(2, attacker);
        return true;
    }

    public int getAttackDamage(Entity entity) {
        return this.damage;
    }

    public boolean isHandEquipped() {
        return true;
    }

    public boolean canDestroySpecial(Tile tile) {
        return tile.id == Tile.web.id;
    }
}
