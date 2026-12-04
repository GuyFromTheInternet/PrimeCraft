package net.minecraft.network.packet;

public abstract class PacketListener {
    public abstract boolean isServer();

    public void handleBlockRegionUpdate(BlockRegionUpdatePacket packet) {
    }

    public void onUnhandledPacket(Packet packet) {
    }

    public void onDisconnect(String reason, Object[] reasonObjects) {
    }

    public void handleDisconnect(DisconnectPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleLogin(LoginPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleMovePlayer(MovePlayerPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleChunkTilesUpdate(ChunkTilesUpdatePacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handlePlayerAction(PlayerActionPacket playerActionPacket) {
        this.onUnhandledPacket(playerActionPacket);
    }

    public void handleTileUpdate(TileUpdatePacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleChunkVisibility(ChunkVisibilityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleAddPlayer(AddPlayerPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleMoveEntity(MoveEntityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleTeleportEntity(TeleportEntityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleUseItem(UseItemPacket useItemPacket) {
        this.onUnhandledPacket(useItemPacket);
    }

    public void handleSetCarriedItem(SetCarriedItemPacket setCarriedItemPacket) {
        this.onUnhandledPacket(setCarriedItemPacket);
    }

    public void handleRemoveEntity(RemoveEntityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleAddItemEntity(AddItemEntityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleTakeItemEntity(TakeItemEntityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleChat(ChatPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleAddEntity(AddEntityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleAnimate(AnimatePacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handlePlayerCommand(PlayerCommandPacket playerCommandPacket) {
        this.onUnhandledPacket(playerCommandPacket);
    }

    public void handlePreLogin(PreLoginPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleAddMob(AddMobPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleSetTime(SetTimePacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleSetSpawn(SetSpawnPositionPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleSetEntityMotion(SetEntityMotionPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleSetEntityData(SetEntityDataPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleRidePacket(SetRidingPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleInteract(InteractPacket interactPacket) {
        this.onUnhandledPacket(interactPacket);
    }

    public void handleEntityEvent(EntityEventPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleSetHealth(SetHealthPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleRespawn(RespawnPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleExplosion(ExplodePacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleContainerOpen(ContainerOpenPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleContainerClose(ContainerClosePacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleContainerClick(ContainerClickPacket containerClickPacket) {
        this.onUnhandledPacket(containerClickPacket);
    }

    public void handleContainerSetSlot(ContainerSetSlotPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleContainerContent(ContainerSetContentPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleSignUpdate(SignUpdatePacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleContainerSetData(ContainerSetDataPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleSetEquippedItem(SetEquippedItemPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleContainerAck(ContainerAckPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleAddPainting(AddPaintingPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleTileEvent(TileEventPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleIncreaseStat(IncreaseStatPacket increaseStatPacket) {
        this.onUnhandledPacket(increaseStatPacket);
    }

    public void handleUseBed(UseBedPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleInput(InputPacket inputPacket) {
        this.onUnhandledPacket(inputPacket);
    }

    public void handleLevelNotice(LevelNoticePacket levelNoticePacket) {
        this.onUnhandledPacket(levelNoticePacket);
    }

    public void handleAddLevelEntity(AddLevelEntityPacket packet) {
        this.onUnhandledPacket(packet);
    }

    public void handleItemData(ItemDataPacket itemDataPacket) {
        this.onUnhandledPacket(itemDataPacket);
    }

    public void handleLevelEvent(LevelEventPacket packet) {
        this.onUnhandledPacket(packet);
    }
}
