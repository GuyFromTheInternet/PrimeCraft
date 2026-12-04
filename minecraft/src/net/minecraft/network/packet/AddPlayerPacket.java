package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import util.Mth;

public class AddPlayerPacket extends Packet {
    public int id;
    public String name;
    public int x;
    public int y;
    public int z;
    public byte yRot;
    public byte xRot;
    public int carriedItem;

    public AddPlayerPacket() {
    }

    public AddPlayerPacket(Player p) {
        this.id = p.entityId;
        this.name = p.name;
        this.x = Mth.floor(p.x * 32.0);
        this.y = Mth.floor(p.y * 32.0);
        this.z = Mth.floor(p.z * 32.0);
        this.yRot = (byte)(p.yRot * 256.0F / 360.0F);
        this.xRot = (byte)(p.xRot * 256.0F / 360.0F);
        ItemInstance item = p.inventory.getSelected();
        this.carriedItem = item == null ? 0 : item.id;
    }

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.name = readString(dis, 16);
        this.x = dis.readInt();
        this.y = dis.readInt();
        this.z = dis.readInt();
        this.yRot = dis.readByte();
        this.xRot = dis.readByte();
        this.carriedItem = dis.readShort();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        writeString(this.name, dos);
        dos.writeInt(this.x);
        dos.writeInt(this.y);
        dos.writeInt(this.z);
        dos.writeByte(this.yRot);
        dos.writeByte(this.xRot);
        dos.writeShort(this.carriedItem);
    }

    public void handle(PacketListener listener) {
        listener.handleAddPlayer(this);
    }

    public int getEstimatedSize() {
        return 28;
    }
}
