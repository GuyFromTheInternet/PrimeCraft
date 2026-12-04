package net.minecraft.client.renderer.entity;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.Options;
import net.minecraft.client.gui.Font;
import net.minecraft.client.model.ChickenModel;
import net.minecraft.client.model.CowModel;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.PigModel;
import net.minecraft.client.model.SheepFurModel;
import net.minecraft.client.model.SheepModel;
import net.minecraft.client.model.SkeletonModel;
import net.minecraft.client.model.SlimeModel;
import net.minecraft.client.model.SquidModel;
import net.minecraft.client.model.WolfModel;
import net.minecraft.client.model.ZombieModel;
import net.minecraft.client.renderer.ItemInHandRenderer;
import net.minecraft.client.renderer.Textures;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.Painting;
import net.minecraft.world.entity.animal.Chicken;
import net.minecraft.world.entity.animal.Cow;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.animal.Sheep;
import net.minecraft.world.entity.animal.Squid;
import net.minecraft.world.entity.animal.Wolf;
import net.minecraft.world.entity.item.Boat;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Ghast;
import net.minecraft.world.entity.monster.Giant;
import net.minecraft.world.entity.monster.Skeleton;
import net.minecraft.world.entity.monster.Slime;
import net.minecraft.world.entity.monster.Spider;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.entity.projectile.FishingHook;
import net.minecraft.world.entity.projectile.Snowball;
import net.minecraft.world.entity.projectile.ThrownEgg;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class EntityRenderDispatcher {
    private Map<Class<? extends Entity>, EntityRenderer<? extends Entity>> renderers = new HashMap<>();
    public static EntityRenderDispatcher instance = new EntityRenderDispatcher();
    private Font font;
    public static double xOff;
    public static double yOff;
    public static double zOff;
    public Textures textures;
    public ItemInHandRenderer itemInHandRenderer;
    public Level level;
    public Mob player;
    public float playerRotY;
    public float playerRotX;
    public Options options;
    public double xPlayer;
    public double yPlayer;
    public double zPlayer;

    private EntityRenderDispatcher() {
        this.renderers.put(Spider.class, new SpiderRenderer());
        this.renderers.put(Pig.class, new PigRenderer(new PigModel(), new PigModel(0.5F), 0.7F));
        this.renderers.put(Sheep.class, new SheepRenderer(new SheepModel(), new SheepFurModel(), 0.7F));
        this.renderers.put(Cow.class, new CowRenderer(new CowModel(), 0.7F));
        this.renderers.put(Wolf.class, new WolfRenderer(new WolfModel(), 0.5F));
        this.renderers.put(Chicken.class, new ChickenRenderer(new ChickenModel(), 0.3F));
        this.renderers.put(Creeper.class, new CreeperRenderer());
        this.renderers.put(Skeleton.class, new HumanoidMobRenderer(new SkeletonModel(), 0.5F));
        this.renderers.put(Zombie.class, new HumanoidMobRenderer(new ZombieModel(), 0.5F));
        this.renderers.put(Slime.class, new SlimeRenderer(new SlimeModel(16), new SlimeModel(0), 0.25F));
        this.renderers.put(Player.class, new PlayerRenderer());
        this.renderers.put(Giant.class, new GiantMobRenderer(new ZombieModel(), 0.5F, 6.0F));
        this.renderers.put(Ghast.class, new GhastRenderer());
        this.renderers.put(Squid.class, new SquidRenderer(new SquidModel(), 0.7F));
        this.renderers.put(Mob.class, new MobRenderer(new HumanoidModel(), 0.5F));
        this.renderers.put(Entity.class, new DefaultRenderer());
        this.renderers.put(Painting.class, new PaintingRenderer());
        this.renderers.put(Arrow.class, new ArrowRenderer());
        this.renderers.put(Snowball.class, new ItemSpriteRenderer(Item.snowBall));
        this.renderers.put(ThrownEgg.class, new ItemSpriteRenderer(Item.egg));
        this.renderers.put(Fireball.class, new FireballRenderer());
        this.renderers.put(ItemEntity.class, new ItemRenderer());
        this.renderers.put(PrimedTnt.class, new TntRenderer());
        this.renderers.put(FallingTile.class, new FallingTileRenderer());
        this.renderers.put(Minecart.class, new MinecartRenderer());
        this.renderers.put(Boat.class, new BoatRenderer());
        this.renderers.put(FishingHook.class, new FishingHookRenderer());
        this.renderers.put(Lightning.class, new LightningRenderer());

        for (EntityRenderer er : this.renderers.values()) {
            er.init(this);
        }
    }

    public <T extends Entity> EntityRenderer<T> getRenderer(Class<? extends Entity> e) {
        EntityRenderer rendererId = this.renderers.get(e);
        if (rendererId == null && e != Entity.class) {
            rendererId = this.getRenderer((Class<? extends Entity>)e.getSuperclass());
            this.renderers.put(e, rendererId);
        }

        return rendererId;
    }

    public <T extends Entity> EntityRenderer<T> getRenderer(Entity entity) {
        return this.getRenderer((Class<? extends Entity>)entity.getClass());
    }

    public void prepare(Level level, Textures textures, Font font, Mob player, Options options, float a) {
        this.level = level;
        this.textures = textures;
        this.options = options;
        this.player = player;
        this.font = font;
        if (player.isSleeping()) {
            int t = level.getTile(Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z));
            if (t == Tile.bed.id) {
                int data = level.getData(Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z));
                int direction = data & 3;
                this.playerRotY = direction * 90 + 180;
                this.playerRotX = 0.0F;
            }
        } else {
            this.playerRotY = player.yRotO + (player.yRot - player.yRotO) * a;
            this.playerRotX = player.xRotO + (player.xRot - player.xRotO) * a;
        }

        this.xPlayer = player.xOld + (player.x - player.xOld) * a;
        this.yPlayer = player.yOld + (player.y - player.yOld) * a;
        this.zPlayer = player.zOld + (player.z - player.zOld) * a;
    }

    public void render(Entity entity, float a) {
        double x = entity.xOld + (entity.x - entity.xOld) * a;
        double y = entity.yOld + (entity.y - entity.yOld) * a;
        double z = entity.zOld + (entity.z - entity.zOld) * a;
        float r = entity.yRotO + (entity.yRot - entity.yRotO) * a;
        float br = entity.getBrightness(a);
        GL11.glColor3f(br, br, br);
        this.render(entity, x - xOff, y - yOff, z - zOff, r, a);
    }

    public void render(Entity entity, double x, double y, double z, float rot, float a) {
        EntityRenderer renderer = this.getRenderer(entity);
        if (renderer != null) {
            renderer.render(entity, x, y, z, rot, a);
            renderer.postRender(entity, x, y, z, rot, a);
        }
    }

    public void setLevel(Level level) {
        this.level = level;
    }

    public double distanceToSqr(double x, double y, double z) {
        double xd = x - this.xPlayer;
        double yd = y - this.yPlayer;
        double zd = z - this.zPlayer;
        return xd * xd + yd * yd + zd * zd;
    }

    public Font getFont() {
        return this.font;
    }
}
