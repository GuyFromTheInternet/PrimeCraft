package net.minecraft.world.entity.player;

import net.minecraft.world.item.FishingRodItem;
import net.minecraft.client.renderer.texture.Icon;
import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import java.util.List;
import net.minecraft.Pos;
import net.minecraft.stats.Achievements;
import net.minecraft.stats.Stat;
import net.minecraft.stats.Stats;
import net.minecraft.world.Container;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.animal.Wolf;
import net.minecraft.world.entity.item.Boat;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Ghast;
import net.minecraft.world.entity.monster.Monster;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.entity.projectile.FishingHook;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.InventoryMenu;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.BedTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import net.minecraft.world.phys.AABB;
import util.Mth;

public abstract class Player extends Mob {
    public Inventory inventory = new Inventory(this);
    public AbstractContainerMenu inventoryMenu;
    public AbstractContainerMenu containerMenu;
    public byte userType = 0;
    public int score = 0;
    public float oBob;
    public float bob;
    public boolean swinging = false;
    public int swingTime = 0;
    public String name;
    public int dimension;
    public String cloakTexture;
    public double xCloakO;
    public double yCloakO;
    public double zCloakO;
    public double xCloak;
    public double yCloak;
    public double zCloak;
    protected boolean playerIsSleeping;
    public Pos bedPosition;
    private int sleepCounter;
    public float bedOffsetX;
    public float bedOffsetY;
    public float bedOffsetZ;
    private Pos respawnPosition;
    private Pos minecartStart;
    public int changingDimensionDelay = 20;
    protected boolean isInsidePortal = false;
    public float portalTime;
    public float oPortalTime;
    private int dmgSpill = 0;
    public FishingHook fishing = null;

    public Player(Level level) {
        super(level);
        this.inventoryMenu = new InventoryMenu(this.inventory, !level.isOnline);
        this.containerMenu = this.inventoryMenu;
        this.heightOffset = 1.62F;
        Pos spawnPos = level.getSharedSpawnPos();
        this.moveTo(spawnPos.x + 0.5, spawnPos.y + 1, spawnPos.z + 0.5, 0.0F, 0.0F);
        this.health = 20;
        this.modelName = "humanoid";
        this.rotOffs = 180.0F;
        this.flameTime = 20;
        this.textureName = "/mob/char.png";
    }

    protected void defineSynchedData() {
        super.defineSynchedData();
        this.entityData.define(16, (byte)0);
    }

    public void tick() {
        if (this.isSleeping()) {
            this.sleepCounter++;
            if (this.sleepCounter > 100) {
                this.sleepCounter = 100;
            }

            if (!this.level.isOnline) {
                if (!this.checkBed()) {
                    this.stopSleepInBed(true, true, false);
                } else if (this.level.isDay()) {
                    this.stopSleepInBed(false, true, true);
                }
            }
        } else if (this.sleepCounter > 0) {
            this.sleepCounter++;
            if (this.sleepCounter >= 110) {
                this.sleepCounter = 0;
            }
        }

        super.tick();
        if (!this.level.isOnline && this.containerMenu != null && !this.containerMenu.stillValid(this)) {
            this.closeContainer();
            this.containerMenu = this.inventoryMenu;
        }

        this.xCloakO = this.xCloak;
        this.yCloakO = this.yCloak;
        this.zCloakO = this.zCloak;
        double xca = this.x - this.xCloak;
        double yca = this.y - this.yCloak;
        double zca = this.z - this.zCloak;
        double m = 10.0;
        if (xca > m) {
            this.xCloakO = this.xCloak = this.x;
        }

        if (zca > m) {
            this.zCloakO = this.zCloak = this.z;
        }

        if (yca > m) {
            this.yCloakO = this.yCloak = this.y;
        }

        if (xca < -m) {
            this.xCloakO = this.xCloak = this.x;
        }

        if (zca < -m) {
            this.zCloakO = this.zCloak = this.z;
        }

        if (yca < -m) {
            this.yCloakO = this.yCloak = this.y;
        }

        this.xCloak += xca * 0.25;
        this.zCloak += zca * 0.25;
        this.yCloak += yca * 0.25;
        this.awardStat(Stats.playOneMinute, 1);
        if (this.riding == null) {
            this.minecartStart = null;
        }
    }

    protected boolean isImmobile() {
        return this.health <= 0 || this.isSleeping();
    }

    protected void closeContainer() {
        this.containerMenu = this.inventoryMenu;
    }

    public void prepareCustomTextures() {
        this.cloakTexture = "http://s3.amazonaws.com/MinecraftCloaks/" + this.name + ".png";
        this.customTextureUrl2 = this.cloakTexture;
    }

    public void rideTick() {
        double x0 = this.x;
        double y0 = this.y;
        double z0 = this.z;
        super.rideTick();
        this.oBob = this.bob;
        this.bob = 0.0F;
        this.countRiding(this.x - x0, this.y - y0, this.z - z0);
    }

    public void resetPos() {
        this.heightOffset = 1.62F;
        this.setSize(0.6F, 1.8F);
        super.resetPos();
        this.health = 20;
        this.deathTime = 0;
    }

    protected void updateAi() {
        if (this.swinging) {
            this.swingTime++;
            if (this.swingTime >= 8) {
                this.swingTime = 0;
                this.swinging = false;
            }
        } else {
            this.swingTime = 0;
        }

        this.attackAnim = this.swingTime / 8.0F;
    }

    public void aiStep() {
        if (this.level.difficulty == 0 && this.health < 20 && this.tickCount % 20 * 12 == 0) {
            this.heal(1);
        }

        this.inventory.tick();
        this.oBob = this.bob;
        super.aiStep();
        float tBob = Mth.sqrt(this.xd * this.xd + this.zd * this.zd);
        float tTilt = (float)Math.atan(-this.yd * 0.2F) * 15.0F;
        if (tBob > 0.1F) {
            tBob = 0.1F;
        }

        if (!this.onGround || this.health <= 0) {
            tBob = 0.0F;
        }

        if (this.onGround || this.health <= 0) {
            tTilt = 0.0F;
        }

        this.bob = this.bob + (tBob - this.bob) * 0.4F;
        this.tilt = this.tilt + (tTilt - this.tilt) * 0.8F;
        if (this.health > 0) {
            List entities = this.level.getEntities(this, this.bb.grow(1.0, 0.0, 1.0));
            if (entities != null) {
                for (int i = 0; i < entities.size(); i++) {
                    Entity e = (Entity)entities.get(i);
                    if (!e.removed) {
                        this.touch(e);
                    }
                }
            }
        }
    }

    private void touch(Entity entity) {
        entity.playerTouch(this);
    }

    public int getScore() {
        return this.score;
    }

    public void die(Entity source) {
        super.die(source);
        this.setSize(0.2F, 0.2F);
        this.setPos(this.x, this.y, this.z);
        this.yd = 0.1F;
        if (this.name.equals("Notch")) {
            this.drop(new ItemInstance(Item.apple, 1), true);
        }

        this.inventory.dropAll();
        if (source != null) {
            this.xd = -Mth.cos((this.hurtDir + this.yRot) * (float) Math.PI / 180.0F) * 0.1F;
            this.zd = -Mth.sin((this.hurtDir + this.yRot) * (float) Math.PI / 180.0F) * 0.1F;
        } else {
            this.xd = this.zd = 0.0;
        }

        this.heightOffset = 0.1F;
        this.awardStat(Stats.deaths, 1);
    }

    public void awardKillScore(Entity victim, int score) {
        this.score += score;
        if (victim instanceof Player) {
            this.awardStat(Stats.playerKills, 1);
        } else {
            this.awardStat(Stats.mobKills, 1);
        }
    }

    public void drop() {
        this.drop(this.inventory.removeItem(this.inventory.selected, 1), false);
    }

    public void drop(ItemInstance item) {
        this.drop(item, false);
    }

    public void drop(ItemInstance item, boolean randomly) {
        if (item != null) {
            ItemEntity thrownItem = new ItemEntity(this.level, this.x, this.y - 0.3F + this.getHeadHeight(), this.z, item);
            thrownItem.throwTime = 40;
            float pow = 0.1F;
            if (randomly) {
                float pow2 = this.random.nextFloat() * 0.5F;
                float dir = this.random.nextFloat() * (float) Math.PI * 2.0F;
                thrownItem.xd = -Mth.sin(dir) * pow2;
                thrownItem.zd = Mth.cos(dir) * pow2;
                thrownItem.yd = 0.2F;
            } else {
                pow = 0.3F;
                thrownItem.xd = -Mth.sin(this.yRot / 180.0F * (float) Math.PI) * Mth.cos(this.xRot / 180.0F * (float) Math.PI) * pow;
                thrownItem.zd = Mth.cos(this.yRot / 180.0F * (float) Math.PI) * Mth.cos(this.xRot / 180.0F * (float) Math.PI) * pow;
                thrownItem.yd = -Mth.sin(this.xRot / 180.0F * (float) Math.PI) * pow + 0.1F;
                pow = 0.02F;
                float dir2 = this.random.nextFloat() * (float) Math.PI * 2.0F;
                pow *= this.random.nextFloat();
                thrownItem.xd = thrownItem.xd + Math.cos(dir2) * pow;
                thrownItem.yd = thrownItem.yd + (this.random.nextFloat() - this.random.nextFloat()) * 0.1F;
                thrownItem.zd = thrownItem.zd + Math.sin(dir2) * pow;
            }

            this.reallyDrop(thrownItem);
            this.awardStat(Stats.drop, 1);
        }
    }

    protected void reallyDrop(ItemEntity thrownItem) {
        this.level.addEntity(thrownItem);
    }

    public float getDestroySpeed(Tile tile) {
        float speed = this.inventory.getDestroySpeed(tile);
        if (this.isUnderLiquid(Material.water)) {
            speed /= 5.0F;
        }

        if (!this.onGround) {
            speed /= 5.0F;
        }

        return speed;
    }

    public boolean canDestroy(Tile tile) {
        return this.inventory.canDestroy(tile);
    }

    public void readAdditionalSaveData(CompoundTag entityTag) {
        super.readAdditionalSaveData(entityTag);
        ListTag inventoryList = entityTag.getList("Inventory");
        this.inventory.load(inventoryList);
        this.dimension = entityTag.getInt("Dimension");
        this.playerIsSleeping = entityTag.getBoolean("Sleeping");
        this.sleepCounter = entityTag.getShort("SleepTimer");
        if (this.playerIsSleeping) {
            this.bedPosition = new Pos(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z));
            this.stopSleepInBed(true, true, false);
        }

        if (entityTag.contains("SpawnX") && entityTag.contains("SpawnY") && entityTag.contains("SpawnZ")) {
            this.respawnPosition = new Pos(entityTag.getInt("SpawnX"), entityTag.getInt("SpawnY"), entityTag.getInt("SpawnZ"));
        }
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
        entityTag.put("Inventory", this.inventory.save(new ListTag<>()));
        entityTag.putInt("Dimension", this.dimension);
        entityTag.putBoolean("Sleeping", this.playerIsSleeping);
        entityTag.putShort("SleepTimer", (short)this.sleepCounter);
        if (this.respawnPosition != null) {
            entityTag.putInt("SpawnX", this.respawnPosition.x);
            entityTag.putInt("SpawnY", this.respawnPosition.y);
            entityTag.putInt("SpawnZ", this.respawnPosition.z);
        }
    }

    public void openContainer(Container container) {
    }

    public void startCrafting(int x, int y, int z) {
    }

    public void take(Entity e, int orgCount) {
    }

    public float getHeadHeight() {
        return 0.12F;
    }

    protected void setDefaultHeadHeight() {
        this.heightOffset = 1.62F;
    }

    public boolean hurt(Entity source, int dmg) {
        this.noActionTime = 0;
        if (this.health <= 0) {
            return false;
        }

        if (this.isSleeping() && !this.level.isOnline) {
            this.stopSleepInBed(true, true, false);
        }

        if (source instanceof Monster || source instanceof Arrow) {
            if (this.level.difficulty == 0) {
                dmg = 0;
            }

            if (this.level.difficulty == 1) {
                dmg = dmg / 3 + 1;
            }

            if (this.level.difficulty == 3) {
                dmg = dmg * 3 / 2;
            }
        }

        if (dmg == 0) {
            return false;
        }

        Entity e = source;
        if (e instanceof Arrow && ((Arrow)e).owner != null) {
            e = ((Arrow)e).owner;
        }

        if (e instanceof Mob) {
            this.sendWolvesAgainst((Mob)e, false);
        }

        this.awardStat(Stats.damageTaken, dmg);
        return super.hurt(source, dmg);
    }

    protected boolean isPvpOn() {
        return false;
    }

    protected void sendWolvesAgainst(Mob attacker, boolean skipSitting) {
        if (!(attacker instanceof Creeper) && !(attacker instanceof Ghast)) {
            if (attacker instanceof Wolf) {
                Wolf wolf = (Wolf)attacker;
                if (wolf.isTame() && this.name.equals(wolf.getOwner())) {
                    return;
                }
            }

            if (!(attacker instanceof Player) || this.isPvpOn()) {
                for (Entity e : this.level
                    .getEntitiesOfClass(Wolf.class, AABB.newTemp(this.x, this.y, this.z, this.x + 1.0, this.y + 1.0, this.z + 1.0).grow(16.0, 4.0, 16.0))) {
                    Wolf wolf = (Wolf)e;
                    if (wolf.isTame() && wolf.getAttackTarget() == null && this.name.equals(wolf.getOwner()) && (!skipSitting || !wolf.isSitting())) {
                        wolf.setSitting(false);
                        wolf.setAttackTarget(attacker);
                    }
                }
            }
        }
    }

    protected void actuallyHurt(int dmg) {
        int absorb = 25 - this.inventory.getArmorValue();
        int v = dmg * absorb + this.dmgSpill;
        this.inventory.hurtArmor(dmg);
        dmg = v / 25;
        this.dmgSpill = v % 25;
        super.actuallyHurt(dmg);
    }

    public void openFurnace(FurnaceTileEntity e) {
    }

    public void openTrap(DispenserTileEntity trap) {
    }

    public void openTextEdit(SignTileEntity tileEntity) {
    }

    public void interact(Entity entity) {
        if (!entity.interact(this)) {
            ItemInstance item = this.getSelectedItem();
            if (item != null && entity instanceof Mob) {
                item.interactEnemy((Mob)entity);
                if (item.count <= 0) {
                    item.snap(this);
                    this.removeSelectedItem();
                }
            }
        }
    }

    public ItemInstance getSelectedItem() {
        return this.inventory.getSelected();
    }

    public void removeSelectedItem() {
        this.inventory.setItem(this.inventory.selected, null);
    }

    public double getRidingHeight() {
        return this.heightOffset - 0.5F;
    }

    public void swing() {
        this.swingTime = -1;
        this.swinging = true;
    }

    public void attack(Entity entity) {
        int dmg = this.inventory.getAttackDamage(entity);
        if (dmg > 0) {
            if (this.yd < 0.0) {
                dmg++;
            }

            entity.hurt(this, dmg);
            ItemInstance item = this.getSelectedItem();
            if (item != null && entity instanceof Mob) {
                item.hurtEnemy((Mob)entity, this);
                if (item.count <= 0) {
                    item.snap(this);
                    this.removeSelectedItem();
                }
            }

            if (entity instanceof Mob) {
                if (entity.isAlive()) {
                    this.sendWolvesAgainst((Mob)entity, true);
                }

                this.awardStat(Stats.damageDealt, dmg);
            }
        }
    }

    public void respawn() {
    }

    public abstract void prepareForTick();

    public void carriedChanged(ItemInstance item) {
    }

    public void remove() {
        super.remove();
        this.inventoryMenu.removed(this);
        if (this.containerMenu != null) {
            this.containerMenu.removed(this);
        }
    }

    public boolean isInWall() {
        return !this.playerIsSleeping && super.isInWall();
    }

    public BedSleepingResult startSleepInBed(int x, int y, int z) {
        if (!this.level.isOnline) {
            if (this.isSleeping() || !this.isAlive()) {
                return BedSleepingResult.OTHER_PROBLEM;
            }

            if (this.level.dimension.foggy) {
                return BedSleepingResult.NOT_POSSIBLE_HERE;
            }

            if (this.level.isDay()) {
                return BedSleepingResult.NOT_POSSIBLE_NOW;
            }

            if (Math.abs(this.x - x) > 3.0 || Math.abs(this.y - y) > 2.0 || Math.abs(this.z - z) > 3.0) {
                return BedSleepingResult.TOO_FAR_AWAY;
            }
        }

        this.setSize(0.2F, 0.2F);
        this.heightOffset = 0.2F;
        if (this.level.hasChunkAt(x, y, z)) {
            int data = this.level.getData(x, y, z);
            int direction = BedTile.getDirection(data);
            float xo = 0.5F;
            float zo = 0.5F;
            switch (direction) {
                case 0:
                    zo = 0.9F;
                    break;
                case 1:
                    xo = 0.1F;
                    break;
                case 2:
                    zo = 0.1F;
                    break;
                case 3:
                    xo = 0.9F;
            }

            this.setBedOffset(direction);
            this.setPos(x + xo, y + 0.9375F, z + zo);
        } else {
            this.setPos(x + 0.5F, y + 0.9375F, z + 0.5F);
        }

        this.playerIsSleeping = true;
        this.sleepCounter = 0;
        this.bedPosition = new Pos(x, y, z);
        this.xd = this.zd = this.yd = 0.0;
        if (!this.level.isOnline) {
            this.level.updateSleepingPlayerList();
        }

        return BedSleepingResult.OK;
    }

    private void setBedOffset(int bedDirection) {
        this.bedOffsetX = 0.0F;
        this.bedOffsetZ = 0.0F;
        switch (bedDirection) {
            case 0:
                this.bedOffsetZ = -1.8F;
                break;
            case 1:
                this.bedOffsetX = 1.8F;
                break;
            case 2:
                this.bedOffsetZ = 1.8F;
                break;
            case 3:
                this.bedOffsetX = -1.8F;
        }
    }

    public void stopSleepInBed(boolean forcefulWakeUp, boolean updateLevelList, boolean saveRespawnPoint) {
        this.setSize(0.6F, 1.8F);
        this.setDefaultHeadHeight();
        Pos bedPosition = this.bedPosition;
        Pos standUp = this.bedPosition;
        if (bedPosition != null && this.level.getTile(bedPosition.x, bedPosition.y, bedPosition.z) == Tile.bed.id) {
            BedTile.setOccupied(this.level, bedPosition.x, bedPosition.y, bedPosition.z, false);
            standUp = BedTile.findStandUpPosition(this.level, bedPosition.x, bedPosition.y, bedPosition.z, 0);
            if (standUp == null) {
                standUp = new Pos(bedPosition.x, bedPosition.y + 1, bedPosition.z);
            }

            this.setPos(standUp.x + 0.5F, standUp.y + this.heightOffset + 0.1F, standUp.z + 0.5F);
        }

        this.playerIsSleeping = false;
        if (!this.level.isOnline && updateLevelList) {
            this.level.updateSleepingPlayerList();
        }

        if (forcefulWakeUp) {
            this.sleepCounter = 0;
        } else {
            this.sleepCounter = 100;
        }

        if (saveRespawnPoint) {
            this.setRespawnPosition(this.bedPosition);
        }
    }

    private boolean checkBed() {
        return this.level.getTile(this.bedPosition.x, this.bedPosition.y, this.bedPosition.z) == Tile.bed.id;
    }

    public static Pos getBedRespawnPosition(Level level, Pos pos) {
        ChunkSource parent = level.getChunkSource();
        parent.create(pos.x - 3 >> 4, pos.z - 3 >> 4);
        parent.create(pos.x + 3 >> 4, pos.z - 3 >> 4);
        parent.create(pos.x - 3 >> 4, pos.z + 3 >> 4);
        parent.create(pos.x + 3 >> 4, pos.z + 3 >> 4);
        return level.getTile(pos.x, pos.y, pos.z) != Tile.bed.id ? null : BedTile.findStandUpPosition(level, pos.x, pos.y, pos.z, 0);
    }

    public float getSleepRotation() {
        if (this.bedPosition != null) {
            int data = this.level.getData(this.bedPosition.x, this.bedPosition.y, this.bedPosition.z);
            int direction = BedTile.getDirection(data);
            switch (direction) {
                case 0:
                    return 90.0F;
                case 1:
                    return 0.0F;
                case 2:
                    return 270.0F;
                case 3:
                    return 180.0F;
            }
        }

        return 0.0F;
    }

    public boolean isSleeping() {
        return this.playerIsSleeping;
    }

    public boolean isSleepingLongEnough() {
        return this.playerIsSleeping && this.sleepCounter >= 100;
    }

    public int getSleepTimer() {
        return this.sleepCounter;
    }

    public void displayClientMessage(String messageId) {
    }

    public Pos getRespawnPosition() {
        return this.respawnPosition;
    }

    public void setRespawnPosition(Pos respawnPosition) {
        if (respawnPosition != null) {
            this.respawnPosition = new Pos(respawnPosition);
        } else {
            this.respawnPosition = null;
        }
    }

    public void awardStat(Stat stat) {
        this.awardStat(stat, 1);
    }

    public void awardStat(Stat stat, int count) {
    }

    protected void jumpFromGround() {
        super.jumpFromGround();
        this.awardStat(Stats.jump, 1);
    }

    public void travel(float xa, float ya) {
        double x0 = this.x;
        double y0 = this.y;
        double z0 = this.z;
        super.travel(xa, ya);
        this.countMovement(this.x - x0, this.y - y0, this.z - z0);
    }

    private void countMovement(double xd, double yd, double zd) {
        if (this.riding == null) {
            if (this.isUnderLiquid(Material.water)) {
                int round = Math.round(Mth.sqrt(xd * xd + yd * yd + zd * zd) * 100.0F);
                if (round > 0) {
                    this.awardStat(Stats.diveOneCm, round);
                }
            } else if (this.isWasInWater()) {
                int round = Math.round(Mth.sqrt(xd * xd + zd * zd) * 100.0F);
                if (round > 0) {
                    this.awardStat(Stats.swimOneCm, round);
                }
            } else if (this.onLadder()) {
                if (yd > 0.0) {
                    this.awardStat(Stats.climbOneCm, (int)Math.round(yd * 100.0));
                }
            } else if (this.onGround) {
                int round = Math.round(Mth.sqrt(xd * xd + zd * zd) * 100.0F);
                if (round > 0) {
                    this.awardStat(Stats.walkOneCm, round);
                }
            } else {
                int round = Math.round(Mth.sqrt(xd * xd + zd * zd) * 100.0F);
                if (round > 25) {
                    this.awardStat(Stats.flyOneCm, round);
                }
            }
        }
    }

    private void countRiding(double xd, double yd, double zd) {
        if (this.riding != null) {
            int round = Math.round(Mth.sqrt(xd * xd + yd * yd + zd * zd) * 100.0F);
            if (round > 0) {
                if (this.riding instanceof Minecart) {
                    this.awardStat(Stats.minecartOneCm, round);
                    if (this.minecartStart == null) {
                        this.minecartStart = new Pos(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z));
                    } else if (this.minecartStart.distanceTo(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z)) >= 1000.0) {
                        this.awardStat(Achievements.onARail, 1);
                    }
                } else if (this.riding instanceof Boat) {
                    this.awardStat(Stats.boatOneCm, round);
                } else if (this.riding instanceof Pig) {
                    this.awardStat(Stats.pigOneCm, round);
                }
            }
        }
    }

    protected void causeFallDamage(float distance) {
        if (distance >= 2.0F) {
            this.awardStat(Stats.fallOneCm, (int)Math.round(distance * 100.0));
        }

        super.causeFallDamage(distance);
    }

    public void mobKilled(Mob mob) {
        if (mob instanceof Monster) {
            this.awardStat(Achievements.killEnemy);
        }
    }

    public Icon getItemInHandIcon(ItemInstance item) {
        if (item.id == Item.fishingRod.id && this.fishing != null) {
            return ((FishingRodItem)Item.fishingRod).getCastIcon();
        }

        return super.getItemInHandIcon(item);
    }

    public void handleInsidePortal() {
        if (this.changingDimensionDelay > 0) {
            this.changingDimensionDelay = 10;
        } else {
            this.isInsidePortal = true;
        }
    }
}
