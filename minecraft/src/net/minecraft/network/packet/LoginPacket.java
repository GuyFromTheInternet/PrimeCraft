package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class LoginPacket extends Packet {
    public int clientVersion;
    public String userName;
    public long seed;
    public byte dimension;

    public LoginPacket() {
    }

    public LoginPacket(String clientName, int clientVersion) {
        this.userName = clientName;
        this.clientVersion = clientVersion;
    }

    public void read(DataInputStream dis) throws IOException {
        this.clientVersion = dis.readInt();
        this.userName = readString(dis, 16);
        this.seed = dis.readLong();
        this.dimension = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.clientVersion);
        writeString(this.userName, dos);
        dos.writeLong(this.seed);
        dos.writeByte(this.dimension);
    }

    public void handle(PacketListener listener) {
        listener.handleLogin(this);
    }

    public int getEstimatedSize() {
        return 4 + this.userName.length() + 4 + 5;
    }
}
