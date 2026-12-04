package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.FishingHook;
import net.minecraft.world.level.Level;

public class FishingRodItem extends Item {
    public FishingRodItem(int id) {
        super(id);
        this.setMaxDamage(64);
        this.setMaxStackSize(1);
    }

    private Icon iconCast;

    /** {@code <name>_uncast} normally, {@code <name>_cast} while the line is out. */
    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_uncast");
        this.iconCast = register.registerIcon(this.getTextureName() + "_cast");
    }

    /** The rod without its line, held while the hook is out. */
    public Icon getCastIcon() {
        return this.iconCast;
    }

    public boolean isHandEquipped() {
        return true;
    }

    public boolean isMirroredArt() {
        return true;
    }

    public ItemInstance use(ItemInstance instance, Level level, Player player) {
        if (player.fishing != null) {
            int i = player.fishing.retrieve();
            instance.hurt(i, player);
            player.swing();
        } else {
            level.playSound(player, "random.bow", 0.5F, 0.4F / (random.nextFloat() * 0.4F + 0.8F));
            if (!level.isOnline) {
                level.addEntity(new FishingHook(level, player));
            }

            player.swing();
        }

        return instance;
    }
}
