package net.minecraft.client.player;

import com.mojang.nbt.CompoundTag;
import net.minecraft.client.Minecraft;
import net.minecraft.client.User;
import net.minecraft.client.gui.inventory.ContainerScreen;
import net.minecraft.client.gui.inventory.CraftingScreen;
import net.minecraft.client.gui.inventory.FurnaceScreen;
import net.minecraft.client.gui.inventory.TextEditScreen;
import net.minecraft.client.gui.inventory.TrapScreen;
import net.minecraft.client.particle.TakeAnimationParticle;
import net.minecraft.stats.Achievement;
import net.minecraft.stats.Achievements;
import net.minecraft.stats.Stat;
import net.minecraft.world.Container;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import util.Mth;
import util.SmoothFloat;

public class LocalPlayer extends Player {
    public Input input;
    protected Minecraft minecraft;
    private SmoothFloat smoothFlyX = new SmoothFloat();
    private SmoothFloat smoothFlyY = new SmoothFloat();
    private SmoothFloat smoothFlyZ = new SmoothFloat();

    public LocalPlayer(Minecraft minecraft, Level level, User user, int dimension) {
        super(level);
        this.minecraft = minecraft;
        this.dimension = dimension;
        // Under the test harness the player keeps the default skin: no download, and reproducible screenshots.
        if (user != null && user.name != null && user.name.length() > 0 && minecraft.harness == null) {
            this.customTextureUrl = "http://s3.amazonaws.com/MinecraftSkins/" + user.name + ".png";
        }

        this.name = user.name;
    }

    public void move(double xa, double ya, double za) {
        super.move(xa, ya, za);
    }

    public void updateAi() {
        super.updateAi();
        this.xxa = this.input.xa;
        this.yya = this.input.ya;
        this.jumping = this.input.jumping;
    }

    public void aiStep() {
        if (!this.minecraft.stats.hasAchievement(Achievements.openInventory)) {
            this.minecraft.achievementPopup.popupDescription(Achievements.openInventory);
        }

        this.oPortalTime = this.portalTime;
        if (this.isInsidePortal) {
            if (!this.level.isOnline && this.riding != null) {
                this.ride(null);
            }

            if (this.minecraft.screen != null) {
                this.minecraft.setScreen(null);
            }

            if (this.portalTime == 0.0F) {
                this.minecraft.soundEngine.playUI("portal.trigger", 1.0F, this.random.nextFloat() * 0.4F + 0.8F);
            }

            this.portalTime += 0.0125F;
            if (this.portalTime >= 1.0F) {
                this.portalTime = 1.0F;
                if (!this.level.isOnline) {
                    this.changingDimensionDelay = 10;
                    this.minecraft.soundEngine.playUI("portal.travel", 1.0F, this.random.nextFloat() * 0.4F + 0.8F);
                    this.minecraft.toggleDimension();
                }
            }

            this.isInsidePortal = false;
        } else {
            if (this.portalTime > 0.0F) {
                this.portalTime -= 0.05F;
            }

            if (this.portalTime < 0.0F) {
                this.portalTime = 0.0F;
            }
        }

        if (this.changingDimensionDelay > 0) {
            this.changingDimensionDelay--;
        }

        this.input.tick(this);
        if (this.input.sneaking && this.ySlideOffset < 0.2F) {
            this.ySlideOffset = 0.2F;
        }

        this.checkInTile(this.x - this.bbWidth * 0.35, this.bb.y0 + 0.5, this.z + this.bbWidth * 0.35);
        this.checkInTile(this.x - this.bbWidth * 0.35, this.bb.y0 + 0.5, this.z - this.bbWidth * 0.35);
        this.checkInTile(this.x + this.bbWidth * 0.35, this.bb.y0 + 0.5, this.z - this.bbWidth * 0.35);
        this.checkInTile(this.x + this.bbWidth * 0.35, this.bb.y0 + 0.5, this.z + this.bbWidth * 0.35);
        super.aiStep();
    }

    public void releaseAllKeys() {
        this.input.releaseAllKeys();
    }

    public void setKey(int eventKey, boolean eventKeyState) {
        this.input.setKey(eventKey, eventKeyState);
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
        entityTag.putInt("Score", this.score);
    }

    public void readAdditionalSaveData(CompoundTag entityTag) {
        super.readAdditionalSaveData(entityTag);
        this.score = entityTag.getInt("Score");
    }

    public void closeContainer() {
        super.closeContainer();
        this.minecraft.setScreen(null);
    }

    public void openTextEdit(SignTileEntity sign) {
        this.minecraft.setScreen(new TextEditScreen(sign));
    }

    public void openContainer(Container container) {
        this.minecraft.setScreen(new ContainerScreen(this.inventory, container));
    }

    public void startCrafting(int x, int y, int z) {
        this.minecraft.setScreen(new CraftingScreen(this.inventory, this.level, x, y, z));
    }

    public void openFurnace(FurnaceTileEntity furnace) {
        this.minecraft.setScreen(new FurnaceScreen(this.inventory, furnace));
    }

    public void openTrap(DispenserTileEntity trap) {
        this.minecraft.setScreen(new TrapScreen(this.inventory, trap));
    }

    public void take(Entity e, int orgCount) {
        this.minecraft.particleEngine.add(new TakeAnimationParticle(this.minecraft.level, e, this, -0.5F));
    }

    public int getArmor() {
        return this.inventory.getArmorValue();
    }

    public void chat(String message) {
    }

    public boolean isSneaking() {
        return this.input.sneaking && !this.playerIsSleeping;
    }

    public void hurtTo(int newHealth) {
        int dmg = this.health - newHealth;
        if (dmg <= 0) {
            this.health = newHealth;
            if (dmg < 0) {
                this.invulnerableTime = this.invulnerableDuration / 2;
            }
        } else {
            this.lastHurt = dmg;
            this.lastHealth = this.health;
            this.invulnerableTime = this.invulnerableDuration;
            this.actuallyHurt(dmg);
            this.hurtTime = this.hurtDuration = 10;
        }
    }

    public void respawn() {
        this.minecraft.respawnPlayer(false, 0);
    }

    public void prepareForTick() {
    }

    public void displayClientMessage(String messageId) {
        this.minecraft.gui.displayClientMessage(messageId);
    }

    public void awardStat(Stat stat, int count) {
        if (stat != null) {
            if (stat.isAchievement()) {
                Achievement achievement = (Achievement)stat;
                if (achievement.parent == null || this.minecraft.stats.hasAchievement(achievement.parent)) {
                    if (!this.minecraft.stats.hasAchievement(achievement)) {
                        this.minecraft.achievementPopup.popup(achievement);
                    }

                    this.minecraft.stats.award(stat, count);
                }
            } else {
                this.minecraft.stats.award(stat, count);
            }
        }
    }

    private boolean isSolidTile(int x, int y, int z) {
        return this.level.isSolidTile(x, y, z);
    }

    protected boolean checkInTile(double x, double y, double z) {
        int xTile = Mth.floor(x);
        int yTile = Mth.floor(y);
        int zTile = Mth.floor(z);
        double xd = x - xTile;
        double yd = z - zTile;
        if (this.isSolidTile(xTile, yTile, zTile) || this.isSolidTile(xTile, yTile + 1, zTile)) {
            boolean north = !this.isSolidTile(xTile - 1, yTile, zTile) && !this.isSolidTile(xTile - 1, yTile + 1, zTile);
            boolean east = !this.isSolidTile(xTile + 1, yTile, zTile) && !this.isSolidTile(xTile + 1, yTile + 1, zTile);
            boolean up = !this.isSolidTile(xTile, yTile, zTile - 1) && !this.isSolidTile(xTile, yTile + 1, zTile - 1);
            boolean down = !this.isSolidTile(xTile, yTile, zTile + 1) && !this.isSolidTile(xTile, yTile + 1, zTile + 1);
            byte dir = -1;
            double closest = 9999.0;
            if (north && xd < closest) {
                closest = xd;
                dir = 0;
            }

            if (east && 1.0 - xd < closest) {
                closest = 1.0 - xd;
                dir = 1;
            }

            if (up && yd < closest) {
                closest = yd;
                dir = 4;
            }

            if (down && 1.0 - yd < closest) {
                closest = 1.0 - yd;
                dir = 5;
            }

            float speed = 0.1F;
            if (dir == 0) {
                this.xd = -speed;
            }

            if (dir == 1) {
                this.xd = speed;
            }

            if (dir == 4) {
                this.zd = -speed;
            }

            if (dir == 5) {
                this.zd = speed;
            }
        }

        return false;
    }
}
