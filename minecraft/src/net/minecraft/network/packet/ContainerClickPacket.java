package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.item.ItemInstance;

public class ContainerClickPacket extends Packet {
    public int containerId;
    public int slotNum;
    public int buttonNum;
    public short uid;
    public ItemInstance item;
    public boolean shiftDown;

    public ContainerClickPacket() {
    }

    public ContainerClickPacket(int containerId, int slotNum, int buttonNum, boolean shiftDown, ItemInstance item, short uid) {
        this.containerId = containerId;
        this.slotNum = slotNum;
        this.buttonNum = buttonNum;
        this.item = item;
        this.uid = uid;
        this.shiftDown = shiftDown;
    }

    public void handle(PacketListener listener) {
        listener.handleContainerClick(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.containerId = dis.readByte();
        this.slotNum = dis.readShort();
        this.buttonNum = dis.readByte();
        this.uid = dis.readShort();
        this.shiftDown = dis.readBoolean();
        short id = dis.readShort();
        if (id >= 0) {
            byte count = dis.readByte();
            short damage = dis.readShort();
            this.item = new ItemInstance(id, count, damage);
        } else {
            this.item = null;
        }
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.containerId);
        dos.writeShort(this.slotNum);
        dos.writeByte(this.buttonNum);
        dos.writeShort(this.uid);
        dos.writeBoolean(this.shiftDown);
        if (this.item == null) {
            dos.writeShort(-1);
        } else {
            dos.writeShort(this.item.id);
            dos.writeByte(this.item.count);
            dos.writeShort(this.item.getAuxValue());
        }
    }

    public int getEstimatedSize() {
        return 11;
    }
}
